(* Driver for tests/bridge_cmul_quot_selftest.sh (T11.139.28).
 *
 * The shell script prepends tests/bridge_cmul_cert_shim.ml and the block
 * between BEGIN/END CMR_QUOT_STANDALONE in tools/bridge_cmul.ml, so every
 * assertion below runs the shipped quotient-error certificate helpers inside
 * the real HOL Light kernel.  All terms are abstract variables, word widths
 * and word constants; no task, register, modulus or atom name appears.  The
 * checks cover:
 *   - the zero-hypothesis kernel lemmas and bounded axiom stamps;
 *   - mask-exponent recognition at several widths and refusal otherwise;
 *   - word-operation linearisation rows and tight bounds for masks, join
 *     splitting, shifts and high/low ushr splits;
 *   - both directions of the product-bound derivation;
 *   - the integer binary/adjacent/ordered case lemmas and nonnegative
 *     quotient lemma at concrete integer values.
 *)

open Hol_lib;;

let failures = ref 0;;
let checks = ref 0;;

let ok name cond =
  incr checks;
  if cond then Printf.printf "OK %s\n%!" name
  else begin
    Printf.printf "FAIL %s\n%!" name;
    incr failures
  end;;

let stamp_ok th = List.for_all (fun s -> List.mem s [1;2;3]) (stamp_of th);;
let lemma_ok th = hyp th = [] && stamp_ok th;;

let lit = bridge_int_lit;;
let le a b = BRIDGE_INT_LE a b;;

let bound_ok (atom, side, v, th) =
  hyp th = [] && stamp_ok th &&
  let (l, r) = dest_binop `(<=):int->int->bool` (concl th) in
  if side = 0 then aconv l (lit v) && aconv r atom
  else aconv l atom && aconv r (lit v);;

let row_ok th =
  hyp th = [] && stamp_ok th && is_eq (concl th) &&
  (let (l, r) = dest_eq (concl th) in
   bridge_lf_of_term l <> None && bridge_lf_of_term r <> None);;

let row_ok_from allowed th =
  stamp_ok th && is_eq (concl th) &&
  List.for_all (fun h -> aconv h (concl allowed)) (hyp th) &&
  (let (l, r) = dest_eq (concl th) in
   bridge_lf_of_term l <> None && bridge_lf_of_term r <> None);;

let val_atom_of_eq th =
  match concl th with
  | Comb(Comb(Const("=",_), lhs), _) -> lhs
  | _ -> failwith "expected equality";;

let word_of_val_atom atom =
  match atom with
  | Comb(Const("int_of_num",_), Comb(Const("val",_), w)) -> w
  | _ -> failwith "expected &(val w) atom";;

let has_bound_value bounds side v =
  List.exists (fun (_, s, bv, _) -> s = side && Num.eq_num bv v) bounds;;

(* --- 1. Lemma hygiene and concrete quotient-error instances ---------- *)

let () =
  let lemmas = [CMQ_VAL_DIVMOD_SUBWORD; CMQ_VAL_MASK_LOW_HALF;
                CMQ_VAL_MASK_LOW_HALF_SYM; CMQ_VAL_SUBWORD_JOIN_SPLIT;
                CMQ_VAL_SHL_LOW; CMQ_VAL_USHR_HI_INT; CMQ_VAL_SUBWORD_HI;
                CMQ_INT_BINARY_CASES; CMQ_INT_ADJACENT_CASES;
                CMQ_INT_LT_LE_CASES; CMQ_INT_LE_PRED_LT;
                CMQ_INT_QUOTIENT_NONNEG; CMQ_PROD_BOUND] in
  ok "lemmas: zero hypotheses and bounded stamps"
    (List.for_all lemma_ok lemmas);

  (* concrete nonnegative quotient: &100 = &5 * &17 + &15 *)
  let x = lit (Num.num_of_int 100)
  and q = lit (Num.num_of_int 5)
  and p = lit (Num.num_of_int 17)
  and w = lit (Num.num_of_int 15) in
  let ant = mk_binop `(/\):bool->bool->bool`
      (le (lit cmr_zero) x)
      (mk_binop `(/\):bool->bool->bool`
         (mk_binop `(<):int->int->bool` (lit cmr_zero) p)
         (mk_binop `(/\):bool->bool->bool`
            (mk_binop `(<):int->int->bool` w p)
            (mk_eq(x, mk_binop `(+):int->int->int`
                 (mk_binop `(*):int->int->int` q p) w)))) in
  let ant_th = prove(ant, CONV_TAC INT_REDUCE_CONV) in
  let qconcl = MP (SPECL [x; q; p; w] CMQ_INT_QUOTIENT_NONNEG) ant_th in
  ok "quotient_nonneg: concrete &100=&5*&17+&15"
    (aconv (concl qconcl) (le (lit cmr_zero) q) &&
     List.for_all (fun h -> aconv h ant) (hyp qconcl));

  let r = mk_var("r", `:int`) in
  ok "lt_le_cases: disjunction shape"
    (aconv (concl (SPEC r CMQ_INT_LT_LE_CASES))
       (mk_binop `(\/):bool->bool->bool`
          (mk_binop `(<):int->int->bool` r (lit cmr_zero))
          (le (lit cmr_zero) r)));
  let b = mk_var("b", `:int`) in
  let hlt = ASSUME (mk_binop `(<):int->int->bool` b (lit (Num.num_of_int 7))) in
  let hle = MP (SPECL [b; lit (Num.num_of_int 7)] CMQ_INT_LE_PRED_LT) hlt in
  ok "le_pred_lt: x<7 gives x<=7-1"
    (aconv (concl hle) (le b (mk_binop `(-):int->int->int`
      (lit (Num.num_of_int 7)) (lit cmr_one))) &&
     List.for_all (fun h -> aconv h (concl hlt)) (hyp hle));
;;

(* --- 2. Constants, mask recognition and width independence ----------- *)

let () =
  let m32 = Num.sub_num (Num.power_num (Num.num_of_int 2) (Num.num_of_int 32))
      (Num.num_of_int 1) in
  let m8 = Num.sub_num (Num.power_num (Num.num_of_int 2) (Num.num_of_int 8))
      (Num.num_of_int 1) in
  ok "mask_elim: 2^32-1 at width 64"
    (cmr_q_elim_mask_exponent m32 64 = Some 32);
  ok "mask_elim: 2^32-1 at width 32"
    (cmr_q_elim_mask_exponent m32 32 = Some 32);
  ok "mask_elim: 2^8-1 at width 16"
    (cmr_q_elim_mask_exponent m8 16 = Some 8);
  ok "mask_elim: 2^32-2 refused"
    (cmr_q_elim_mask_exponent (Num.sub_num m32 (Num.num_of_int 1)) 64 = None);
  ok "mask_elim: 2^32-1 wider than width refused"
    (cmr_q_elim_mask_exponent m32 16 = None);
  ok "mask_elim: zero refused"
    (cmr_q_elim_mask_exponent (Num.num_of_int 0) 64 = None);

  let th_norm = cmr_q_norm_th (SPEC `5` CMQ_INT_EXP_PRED) in
  let nx = lit (Num.num_of_int 31) in
  ok "norm_th: &(2 EXP 5 - 1) normalises to &31"
    (aconv (concl th_norm) (mk_eq(nx, nx)));

  let w64 = bridge_finty 64 and w16 = bridge_finty 16 in
  let v64 = mk_var("v64", mk_type("word",[w64]))
  and v16 = mk_var("v16", mk_type("word",[w16])) in
  let b64 = cmr_q_val_le_width v64 and b16 = cmr_q_val_le_width v16 in
  ok "width64: val bound is &(2^64)-&1"
    (lemma_ok b64 &&
     let (l, r) = dest_binop `(<=):int->int->bool` (concl b64) in
     bridge_lf_of_term l <> None && bridge_lf_of_term r <> None &&
     aconv r (lit (Num.sub_num (Num.power_num (Num.num_of_int 2)
         (Num.num_of_int 64)) (Num.num_of_int 1))));
  ok "width16: val bound is &(2^16)-&1"
    (lemma_ok b16 &&
     let (_, r) = dest_binop `(<=):int->int->bool` (concl b16) in
     aconv r (lit (Num.sub_num (Num.power_num (Num.num_of_int 2)
         (Num.num_of_int 16)) (Num.num_of_int 1))));
  let n64 = cmr_q_val_nonneg v64 in
  ok "val_nonneg: zero lower bound"
    (lemma_ok n64 &&
     let (l, _) = dest_binop `(<=):int->int->bool` (concl n64) in
     aconv l (lit cmr_zero));
;;

(* --- 3. Generic word-operation linearisation ------------------------- *)

let () =
  let w64 = bridge_finty 64 in
  let w16 = bridge_finty 16 in
  let x = mk_var("x", mk_type("word",[w64]))
  and y = mk_var("y", mk_type("word",[w64])) in
  let y16 = mk_var("y16", mk_type("word",[w16])) in
  let k32 = mk_numeral (Num.num_of_int 32)
  and k8 = mk_numeral (Num.num_of_int 8) in
  let m32 = Num.sub_num (Num.power_num (Num.num_of_int 2) (Num.num_of_int 32))
      (Num.num_of_int 1) in
  let m8 = Num.sub_num (Num.power_num (Num.num_of_int 2) (Num.num_of_int 8))
      (Num.num_of_int 1) in

  (* mask low half on a 64-bit word *)
  let mask_th = cmr_q_norm_word_th
      (cmr_q_imp_inst 64 CMQ_VAL_MASK_LOW_HALF [y; k32]) in
  let mask_atom = val_atom_of_eq mask_th in
  let (mask_rows, mask_bounds) = cmr_q_linearise_word_ops [mask_atom] [] in
  ok "mask64: two rows (mask + split)"
    (List.length mask_rows >= 2 && List.for_all row_ok mask_rows);
  ok "mask64: tight split bounds"
    (List.length mask_bounds >= 4 && List.for_all bound_ok mask_bounds &&
     has_bound_value mask_bounds 1 m32 &&
     has_bound_value mask_bounds 0 (Num.num_of_int 0));

  (* mask low half at a different width *)
  let mask16_th = cmr_q_norm_word_th
      (cmr_q_imp_inst 16 CMQ_VAL_MASK_LOW_HALF [y16; k8]) in
  let mask16_atom = val_atom_of_eq mask16_th in
  let (mask16_rows, mask16_bounds) =
    cmr_q_linearise_word_ops [mask16_atom] [] in
  ok "mask16: width-independent tight bounds"
    (List.length mask16_rows >= 2 && List.for_all row_ok mask16_rows &&
     List.for_all bound_ok mask16_bounds && has_bound_value mask16_bounds 1 m8);

  (* reversed mask argument order *)
  let mask_sym_th = cmr_q_norm_word_th
      (cmr_q_imp_inst 64 CMQ_VAL_MASK_LOW_HALF_SYM [y; k32]) in
  let mask_sym_atom = val_atom_of_eq mask_sym_th in
  let (sym_rows, sym_bounds) =
    cmr_q_linearise_word_ops [mask_sym_atom] [] in
  ok "mask_sym: same rows and bounds"
    (List.length sym_rows >= 2 && List.for_all row_ok sym_rows &&
     List.for_all bound_ok sym_bounds && has_bound_value sym_bounds 1 m32);

  (* word_join split *)
  let join_th = cmr_q_norm_word_th
      (cmr_q_imp_inst 64 CMQ_VAL_SUBWORD_JOIN_SPLIT [x; y; k32]) in
  let join_atom = val_atom_of_eq join_th in
  let (join_rows, join_bounds) = cmr_q_linearise_word_ops [join_atom] [] in
  ok "join64: three rows (join + two splits)"
    (List.length join_rows >= 3 && List.for_all row_ok join_rows);
  ok "join64: eight tight bounds"
    (List.length join_bounds >= 8 && List.for_all bound_ok join_bounds &&
     has_bound_value join_bounds 1 m32);

  (* shift operators through word equalities *)
  let shl_th = cmr_q_norm_word_th
      (cmr_q_imp_inst 64 CMQ_VAL_SHL_LOW [x; k32]) in
  let shl_word = word_of_val_atom (val_atom_of_eq shl_th) in
  let shl_eq = ASSUME (mk_eq(shl_word, y)) in
  let (shl_rows, shl_bounds) = cmr_q_linearise_word_ops [] [shl_eq] in
  ok "shl: equality linearised with split bounds"
    (List.length shl_rows >= 1 &&
     List.for_all (row_ok_from shl_eq) shl_rows &&
     List.length shl_bounds >= 2 && List.for_all bound_ok shl_bounds);

  let ushr_hi = cmr_q_norm_word_th
      (cmr_q_imp_inst 64 CMQ_VAL_USHR_HI_INT [y; k32]) in
  let ushr_atom =
    fst (dest_binop `(<=):int->int->bool` (concl ushr_hi)) in
  let ushr_word = word_of_val_atom ushr_atom in
  let ushr_eq = ASSUME (mk_eq(ushr_word, x)) in
  let (ushr_rows, ushr_bounds) = cmr_q_linearise_word_ops [] [ushr_eq] in
  ok "ushr: equality linearised with split bounds"
    (List.length ushr_rows >= 1 &&
     List.for_all (row_ok_from ushr_eq) ushr_rows &&
     List.length ushr_bounds >= 1 && List.for_all bound_ok ushr_bounds);
;;

(* --- 3b. SBB/NOT mask family and double-negation involution --------- *)

let row_form_of th =
  let t = concl th in
  if not (is_eq t) then None else
  match bridge_lf_of_term (lhand t), bridge_lf_of_term (rand t) with
  | Some l, Some r -> Some(bridge_lf_add l (bridge_lf_neg r))
  | _ -> None;;

let row_for_atom rows atom =
  List.find_opt (fun th ->
    match row_form_of th with
    | Some (xs, _) -> List.exists (fun (a,k) -> aconv a atom && Num.eq_num k cmr_one) xs
    | None -> false) rows;;

let form_coeff form a = bridge_lf_coeff a (fst form);;
let form_const form = snd form;;

let inst_bitval_lemma bits lem b =
  cmr_q_norm_word_th
    (SPEC b (INST_TYPE [bridge_finty bits, `:N`] lem));;

let bitval_atom_for bits b =
  rand (concl (inst_bitval_lemma bits CMQ_VAL_WORD_NEG_NEG_BITVAL b));;

let check_unary_row bits label rows atom bit_atom exp_bit_coeff exp_const =
  ok (Printf.sprintf "sbb_mask%d: %s row exact" bits label)
    (List.for_all row_ok rows &&
     match row_for_atom rows atom with
     | Some th ->
         (match row_form_of th with
          | Some f ->
              Num.eq_num (form_coeff f atom) cmr_one &&
              Num.eq_num (form_coeff f bit_atom) exp_bit_coeff &&
              Num.eq_num (form_const f) exp_const
          | None -> false)
     | None -> false);;

let () =
  let lemmas = [CMQ_BITVAL_NOT; CMQ_VAL_WORD_NEG_BITVAL;
                CMQ_VAL_WORD_NOT_NEG_BITVAL; CMQ_VAL_WORD_NOT_BITVAL;
                CMQ_VAL_WORD_NEG_NEG_BITVAL; CMQ_WORD_NOT_NEG_BITVAL;
                CMQ_VAL_WORD_NOT_NEG_BITVAL_ALT;
                CMQ_WORD_NOT_AS_SUB_UINT_MAX;
                CMQ_WORD_NOT_NEG_BITVAL_AS_SUB;
                CMQ_WORD_NEG_1_UINT_MAX; CMQ_EXP_MASK_LT;
                CMQ_VAL_WORD_BITVAL_SCALE; CMQ_WORD_SUBWORD_NEG_1;
                CMQ_WORD_USHR_NEG_1;
                CMQ_VAL_WORD_SUBWORD_MASK_BITVAL;
                CMQ_VAL_WORD_USHR_MASK_BITVAL;
                CMQ_VAL_WORD_SUBWORD_NOT_NEG_BITVAL;
                CMQ_VAL_WORD_USHR_NOT_NEG_BITVAL] in
  ok "sbb_mask: zero hypotheses and bounded stamps"
    (List.for_all lemma_ok lemmas);

  let b = mk_var("b",`:bool`) in
  let check_width bits =
    let M = Num.sub_num
        (Num.power_num (Num.num_of_int 2) (Num.num_of_int bits))
        (Num.num_of_int 1) in
    let negM = Num.minus_num M and zero = Num.num_of_int 0
    and one = Num.num_of_int 1 in
    let neg1 = Num.minus_num one in
    let bit_atom = bitval_atom_for bits b in
    let neg_th = inst_bitval_lemma bits CMQ_VAL_WORD_NEG_BITVAL b in
    let notneg_th = inst_bitval_lemma bits CMQ_VAL_WORD_NOT_NEG_BITVAL b in
    let not_th = inst_bitval_lemma bits CMQ_VAL_WORD_NOT_BITVAL b in
    let nn_th = inst_bitval_lemma bits CMQ_VAL_WORD_NEG_NEG_BITVAL b in
    let neg_atom = val_atom_of_eq neg_th in
    let notneg_atom = val_atom_of_eq notneg_th in
    let not_atom = val_atom_of_eq not_th in
    let nn_atom = val_atom_of_eq nn_th in
    let (neg_rows, _) = cmr_q_linearise_word_ops [neg_atom] [] in
    let (notneg_rows, _) = cmr_q_linearise_word_ops [notneg_atom] [] in
    let (not_rows, _) = cmr_q_linearise_word_ops [not_atom] [] in
    let (nn_rows, _) = cmr_q_linearise_word_ops [nn_atom] [] in
    check_unary_row bits "neg" neg_rows neg_atom bit_atom negM zero;
    check_unary_row bits "not_neg" notneg_rows notneg_atom bit_atom M negM;
    check_unary_row bits "not" not_rows not_atom bit_atom one negM;
    check_unary_row bits "neg_neg" nn_rows nn_atom bit_atom neg1 zero;
    (* negative controls: distinct formulas and non-bitval refusal *)
    ok (Printf.sprintf "sbb_mask%d: wrong mask formula is not accepted" bits)
      (not (aconv (concl notneg_th) (concl neg_th)) &&
       (match row_for_atom notneg_rows notneg_atom with
        | Some th -> (match row_form_of th with
            | Some f -> not (Num.eq_num (form_coeff f bit_atom) negM) &&
                        not (Num.eq_num (form_const f) zero)
            | None -> false)
        | None -> false));
    let atom = notneg_atom in
    let w = word_of_val_atom atom in
    let val_app = rand atom and int_num_c = rator atom in
    let val_c = rator val_app in
    let w_not_c = rator w in
    let w_neg = rand w in
    let w_neg_c = rator w_neg in
    let w_word = rand w_neg in
    let word_c = rator w_word in
    let word_one = mk_comb(word_c, mk_numeral one) in
    let neg_one = mk_comb(w_neg_c, word_one) in
    let not_neg_one = mk_comb(w_not_c, neg_one) in
    let bad_atom = mk_comb(int_num_c, mk_comb(val_c, not_neg_one)) in
    let (bad_rows, bad_bounds) = cmr_q_linearise_word_ops [bad_atom] [] in
    ok (Printf.sprintf "sbb_mask%d: non-bitval composition refused" bits)
      (bad_rows = [] && bad_bounds = []);
    (* split connectivity for both word_ushr and word_subword atoms *)
    let check_split k =
      let ktm = mk_numeral (Num.num_of_int k) in
      let th_split = cmr_q_norm_word_th
          (cmr_q_imp_inst bits CMQ_VAL_DIVMOD_SUBWORD [w; ktm]) in
      let (base_atom, rhs) = dest_eq (concl th_split) in
      let (hi_atom, lo_atom) =
        match rhs with
        | Comb(Comb(Const("int_add",_),
                   Comb(Comb(Const("int_mul",_),_), hi)), lo) -> (hi, lo)
        | _ -> failwith "split shape" in
      let check_dir label split_atom =
        let (rows, bounds) = cmr_q_linearise_word_ops [split_atom] [] in
        let base_ok =
          List.exists (fun th ->
            match row_form_of th with
            | Some f ->
                Num.eq_num (form_coeff f base_atom) cmr_one &&
                Num.eq_num (form_coeff f bit_atom) M &&
                Num.eq_num (form_const f) negM
            | None -> false) rows in
        let split_ok =
          List.exists (fun th ->
            match row_form_of th with
            | Some f ->
                Num.eq_num (form_coeff f base_atom) cmr_one &&
                Num.eq_num (form_coeff f hi_atom)
                  (Num.minus_num (Num.power_num (Num.num_of_int 2)
                                    (Num.num_of_int k))) &&
                Num.eq_num (form_coeff f lo_atom) neg1
            | None -> false) rows in
        ok (Printf.sprintf "sbb_mask%d: %s split k=%d connects to base"
              bits label k)
          (base_ok && split_ok && List.length rows >= 2 &&
           bounds <> [] && List.for_all bound_ok bounds) in
      check_dir "ushr" hi_atom;
      check_dir "subword" lo_atom in
    check_split 1;
    check_split (bits / 2);
    let check_exact_split k subword_flag label =
      let L = if subword_flag then k else bits - k in
      let ML = Num.sub_num
          (Num.power_num (Num.num_of_int 2) (Num.num_of_int L))
          (Num.num_of_int 1) in
      let ktm = mk_numeral (Num.num_of_int k) in
      let inst_atom lem =
        let th = cmr_q_norm_word_th (cmr_q_imp_inst bits lem [b; ktm]) in
        val_atom_of_eq th in
      let comp_atom = inst_atom (if subword_flag
        then CMQ_VAL_WORD_SUBWORD_NOT_NEG_BITVAL
        else CMQ_VAL_WORD_USHR_NOT_NEG_BITVAL) in
      let mask_atom = inst_atom (if subword_flag
        then CMQ_VAL_WORD_SUBWORD_MASK_BITVAL
        else CMQ_VAL_WORD_USHR_MASK_BITVAL) in
      let (crow, _) = cmr_q_linearise_word_ops [comp_atom] [] in
      let (mrow, _) = cmr_q_linearise_word_ops [mask_atom] [] in
      let check rows atom want_coeff want_const =
        List.exists (fun th ->
          match row_form_of th with
          | Some f ->
              Num.eq_num (form_coeff f atom) cmr_one &&
              Num.eq_num (form_coeff f bit_atom) want_coeff &&
              Num.eq_num (form_const f) want_const
          | None -> false) rows in
      ok (Printf.sprintf "sbb_mask%d: %s exact row k=%d"
            bits label k)
        (check crow comp_atom ML (Num.minus_num ML) &&
         check mrow mask_atom (Num.minus_num ML) zero) in
    check_exact_split 1 true "subword";
    check_exact_split 1 false "ushr";
    check_exact_split (bits / 2) true "subword";
    check_exact_split (bits / 2) false "ushr" in
  check_width 16;
  check_width 64;
  (* complement-mask connections at both widths *)
  let w16 = bridge_finty 16 and w64 = bridge_finty 64 in
  let alt16 = inst_bitval_lemma 16 CMQ_VAL_WORD_NOT_NEG_BITVAL_ALT b in
  let alt64 = inst_bitval_lemma 64 CMQ_VAL_WORD_NOT_NEG_BITVAL_ALT b in
  let main16 = inst_bitval_lemma 16 CMQ_VAL_WORD_NOT_NEG_BITVAL b in
  let main64 = inst_bitval_lemma 64 CMQ_VAL_WORD_NOT_NEG_BITVAL b in
  let mask_alt_ok bits th =
    let M = Num.sub_num
        (Num.power_num (Num.num_of_int 2) (Num.num_of_int bits))
        (Num.num_of_int 1) in
    match concl th with
    | Comb(Comb(Const("=",_), _), rhs) ->
        (match rhs with
         | Comb(Comb(Const("int_mul",_), c), Comb(Const("int_of_num",_),
             Comb(Const("bitval",_), Comb(Const("~",_), bb))))
             when aconv bb b ->
             (match bridge_lf_num c with
              | Some k -> Num.eq_num k M
              | None -> false)
         | _ -> false)
    | _ -> false in
  ok "sbb_mask16: complement equals ~b mask value"
    (lemma_ok alt16 && mask_alt_ok 16 alt16 &&
     not (aconv (concl alt16) (concl main16)));
  ok "sbb_mask64: complement equals ~b mask value"
    (lemma_ok alt64 && mask_alt_ok 64 alt64 &&
     not (aconv (concl alt64) (concl main64)));
  let inst_all_word bits th =
    let th' = SPEC b th in
    let wty = type_of (lhand (concl th')) in
    INST_TYPE (List.map (fun tv -> (bridge_finty bits, tv)) (tyvars wty)) th' in
  let eqmask16 = inst_all_word 16 CMQ_WORD_NOT_NEG_BITVAL in
  let eqmask64 = inst_all_word 64 CMQ_WORD_NOT_NEG_BITVAL in
  ok "sbb_mask: word_not_neg equals ~b mask word"
    (lemma_ok eqmask16 && lemma_ok eqmask64 &&
     aconv (concl eqmask16) (concl (inst_all_word 16 WORD_NOT_MASK)) &&
     aconv (concl eqmask64) (concl (inst_all_word 64 WORD_NOT_MASK)) &&
     not (aconv (concl eqmask16) (concl eqmask64)));
  let asub16 = SPEC b (INST_TYPE [w16, `:N`] CMQ_WORD_NOT_NEG_BITVAL_AS_SUB) in
  let asub64 = SPEC b (INST_TYPE [w64, `:N`] CMQ_WORD_NOT_NEG_BITVAL_AS_SUB) in
  ok "sbb_mask: complement mask as word_sub UINT_MAX (bitval mask)"
    (hyp asub16 = [] && stamp_ok asub16 &&
     hyp asub64 = [] && stamp_ok asub64 &&
     not (aconv (concl asub16) (concl asub64)) &&
     (let (l, r) = dest_eq (concl asub16) in
      (match l with Comb(Const("word_not",_),_) -> true | _ -> false) &&
      (match r with Comb(Comb(Const("word_sub",_),_),_) -> true | _ -> false)));
  let bvnot = SPEC b CMQ_BITVAL_NOT in
  ok "sbb_mask: bitval complement identity"
    (lemma_ok bvnot);
;;

(* --- 3c. General SHLD join-subword and high-ones mask relationships -- *)

let shld_split_atoms bits x ktm =
  let th_split = cmr_q_norm_word_th
      (cmr_q_imp_inst bits CMQ_VAL_DIVMOD_SUBWORD [x; ktm]) in
  let (base_atom, rhs) = dest_eq (concl th_split) in
  let (hi_atom, lo_atom) =
    match rhs with
    | Comb(Comb(Const("int_add",_),
               Comb(Comb(Const("int_mul",_),_), hi)), lo) -> (hi, lo)
    | _ -> failwith "split shape" in
  (base_atom, hi_atom, lo_atom);;

let check_join_general bits k =
  let w = bridge_finty bits in
  let h = mk_var("h", mk_type("word",[w]))
  and l = mk_var("l", mk_type("word",[w])) in
  let ktm = mk_numeral (Num.num_of_int k) in
  let th = cmr_q_norm_word_th
      (cmr_q_imp_inst bits CMQ_VAL_SUBWORD_JOIN_SPLIT_GEN [h; l; ktm]) in
  let atom = val_atom_of_eq th in
  let (rows, bounds) = cmr_q_linearise_word_ops [atom] [] in
  let (base_h, hi_h, lo_h) = shld_split_atoms bits h ktm in
  let (base_l, hi_l, lo_l) = shld_split_atoms bits l ktm in
  let zero = Num.num_of_int 0 and one = Num.num_of_int 1 in
  let pow_hi = Num.power_num (Num.num_of_int 2) (Num.num_of_int (bits - k)) in
  let pow_k = Num.power_num (Num.num_of_int 2) (Num.num_of_int k) in
  let join_row_ok =
    match row_for_atom rows atom with
    | Some rth ->
        (match row_form_of rth with
         | Some f ->
             Num.eq_num (form_coeff f atom) cmr_one &&
             Num.eq_num (form_coeff f lo_h) (Num.minus_num pow_hi) &&
             Num.eq_num (form_coeff f hi_l) (Num.minus_num one) &&
             Num.eq_num (form_const f) zero
         | None -> false)
    | None -> false in
  let split_row_ok base hi lo =
    List.exists (fun rth ->
      match row_form_of rth with
      | Some f ->
          Num.eq_num (form_coeff f base) cmr_one &&
          Num.eq_num (form_coeff f hi) (Num.minus_num pow_k) &&
          Num.eq_num (form_coeff f lo) (Num.minus_num one)
      | None -> false) rows in
  let expect_splits = k > 0 in
  let split_ok =
    if expect_splits then
      split_row_ok base_h hi_h lo_h && split_row_ok base_l hi_l lo_l
    else true in
  let bounds_ok =
    List.for_all bound_ok bounds &&
    (not expect_splits ||
     (List.length bounds >= 8 &&
      has_bound_value bounds 1 (Num.sub_num pow_k one) &&
      has_bound_value bounds 1 (Num.sub_num pow_hi one))) in
  ok (Printf.sprintf "shld_mask%d: general join split k=%d exact row" bits k)
    (List.for_all row_ok rows && bounds_ok && join_row_ok && split_ok &&
     List.length rows >= (if expect_splits then 3 else 1));
  if k > 0 && k <> bits - k then
    ok (Printf.sprintf "shld_mask%d: wrong shift exponent k=%d not accepted" bits k)
      (match row_for_atom rows atom with
       | Some rth ->
           (match row_form_of rth with
            | Some f ->
                not (Num.eq_num (form_coeff f lo_h) (Num.minus_num pow_k)) &&
                not (Num.eq_num (form_coeff f lo_h)
                       (Num.minus_num
                          (Num.power_num (Num.num_of_int 2)
                             (Num.num_of_int bits))))
            | None -> false)
       | None -> false)
  else ();;

let check_or_mask_variant bits k is_not use_sym =
  let w = bridge_finty bits in
  let x = mk_var("x", mk_type("word",[w])) in
  let ktm = mk_numeral (Num.num_of_int k) in
  let lem =
    match is_not, use_sym with
    | false, false -> CMQ_VAL_WORD_OR_HIGH_MASK
    | false, true -> CMQ_VAL_WORD_OR_HIGH_MASK_SYM
    | true, false -> CMQ_VAL_WORD_OR_HIGH_MASK_NOT
    | true, true -> CMQ_VAL_WORD_OR_HIGH_MASK_NOT_SYM in
  let th = cmr_q_norm_word_th (cmr_q_imp_inst bits lem [x; ktm]) in
  let atom = val_atom_of_eq th in
  let (rows, bounds) = cmr_q_linearise_word_ops [atom] [] in
  let (base_x, hi_x, lo_x) = shld_split_atoms bits x ktm in
  let one = Num.num_of_int 1 in
  let pow_k = Num.power_num (Num.num_of_int 2) (Num.num_of_int k) in
  let pow_hi = Num.power_num (Num.num_of_int 2) (Num.num_of_int (bits - k)) in
  let mask = Num.sub_num
      (Num.power_num (Num.num_of_int 2) (Num.num_of_int bits)) pow_k in
  let row_ok_exact =
    match row_for_atom rows atom with
    | Some rth ->
        (match row_form_of rth with
         | Some f ->
             Num.eq_num (form_coeff f atom) cmr_one &&
             Num.eq_num (form_coeff f lo_x) (Num.minus_num one) &&
             Num.eq_num (form_const f) (Num.minus_num mask)
         | None -> false)
    | None -> false in
  let split_ok =
    k <= 0 ||
    List.exists (fun rth ->
      match row_form_of rth with
      | Some f ->
          Num.eq_num (form_coeff f base_x) cmr_one &&
          Num.eq_num (form_coeff f hi_x) (Num.minus_num pow_k) &&
          Num.eq_num (form_coeff f lo_x) (Num.minus_num one)
      | None -> false) rows in
  let bounds_ok =
    List.for_all bound_ok bounds &&
    (k <= 0 ||
     (List.length bounds >= 4 &&
      has_bound_value bounds 1 (Num.sub_num pow_k one) &&
      has_bound_value bounds 1 (Num.sub_num pow_hi one))) in
  let label = Printf.sprintf "%s%s"
      (if is_not then "not_" else "") (if use_sym then "sym" else "mask") in
  ok (Printf.sprintf "shld_mask%d: high ones %s k=%d exact row" bits label k)
    (List.for_all row_ok rows && bounds_ok && row_ok_exact && split_ok &&
     List.length rows >= (if k > 0 then 2 else 1));;

let () =
  let lemmas = [CMQ_VAL_SUBWORD_JOIN_SPLIT_GEN; CMQ_WORD_HIGH_MASK;
                CMQ_VAL_WORD_HIGH_MASK; CMQ_VAL_WORD_OR_HIGH_MASK;
                CMQ_VAL_WORD_OR_HIGH_MASK_SYM;
                CMQ_VAL_WORD_OR_HIGH_MASK_NOT;
                CMQ_VAL_WORD_OR_HIGH_MASK_NOT_SYM] in
  ok "shld_mask: zero hypotheses and bounded stamps"
    (List.for_all lemma_ok lemmas);

  List.iter (fun (bits, k) -> check_join_general bits k)
    [(16, 1); (16, 8); (32, 9); (32, 16); (64, 9); (64, 32); (64, 55)];
  List.iter (fun bits ->
      let w = bridge_finty bits in
      let h = mk_var("h", mk_type("word",[w]))
      and l = mk_var("l", mk_type("word",[w])) in
      let k = bits / 2 in
      let ktm = mk_numeral (Num.num_of_int k) in
      let old_th = cmr_q_norm_word_th
          (cmr_q_imp_inst bits CMQ_VAL_SUBWORD_JOIN_SPLIT [h; l; ktm]) in
      let gen_th = cmr_q_norm_word_th
          (cmr_q_imp_inst bits CMQ_VAL_SUBWORD_JOIN_SPLIT_GEN [h; l; ktm]) in
      ok (Printf.sprintf
            "shld_mask%d: general join split reduces to half width" bits)
        (lemma_ok old_th && lemma_ok gen_th &&
         aconv (concl old_th) (concl gen_th))) [16; 32; 64];

  List.iter (fun (bits, k) ->
      check_or_mask_variant bits k false false;
      check_or_mask_variant bits k false true)
    [(16, 1); (16, 8); (32, 9); (32, 16); (64, 9); (64, 32)];
  List.iter (fun (bits, k) ->
      check_or_mask_variant bits k true false;
      check_or_mask_variant bits k true true)
    [(16, 1); (64, 9)];

  let pow2 n = Num.power_num (Num.num_of_int 2) (Num.num_of_int n) in
  ok "high_mask_elim: 2^64 - 2^9 at width 64"
    (cmr_q_elim_high_mask_exponent
       (Num.sub_num (pow2 64) (pow2 9)) 64 = Some 9);
  ok "high_mask_elim: 2^64 - 2^9 at width 16 refused"
    (cmr_q_elim_high_mask_exponent
       (Num.sub_num (pow2 64) (pow2 9)) 16 = None);
  ok "high_mask_elim: non-mask 0x200 refused"
    (cmr_q_elim_high_mask_exponent (pow2 9) 64 = None);
  ok "not_mask_elim: 2^9 - 1 at width 64"
    (cmr_q_elim_not_mask_exponent
       (Num.sub_num (pow2 9) (Num.num_of_int 1)) 64 = Some 9);

  (* Negative controls: a non-join subword and a non-mask word_or produce
     no rows and no bounds. *)
  let bits = 64 in
  let w = bridge_finty bits in
  let h = mk_var("h", mk_type("word",[w]))
  and l = mk_var("l", mk_type("word",[w]))
  and y = mk_var("y", mk_type("word",[w])) in
  let ktm = mk_numeral (Num.num_of_int 9) in
  let join_atom = val_atom_of_eq (cmr_q_norm_word_th
      (cmr_q_imp_inst bits CMQ_VAL_SUBWORD_JOIN_SPLIT_GEN [h; l; ktm])) in
  let join_word = word_of_val_atom join_atom in
  let sub_op = rator (rator join_word) and pair = rand join_word in
  let join_input = rand (rator join_word) in
  let z = mk_var("z", type_of join_input) in
  let atom_c = rator join_atom and val_c = rator (rand join_atom) in
  let bad_sub_word = mk_comb(mk_comb(sub_op, z), pair) in
  let bad_sub_atom = mk_comb(atom_c, mk_comb(val_c, bad_sub_word)) in
  let (bad_sub_rows, bad_sub_bounds) =
    cmr_q_linearise_word_ops [bad_sub_atom] [] in
  ok "shld_mask64: non-join subword atom refused"
    (bad_sub_rows = [] && bad_sub_bounds = []);

  let mask_atom = val_atom_of_eq (cmr_q_norm_word_th
      (cmr_q_imp_inst bits CMQ_VAL_WORD_OR_HIGH_MASK [y; ktm])) in
  let mask_word = word_of_val_atom mask_atom in
  let or_op = rator (rator mask_word) and xterm = rand (rator mask_word) in
  let atom_c = rator mask_atom and val_c = rator (rand mask_atom) in
  let bad_or_word = mk_comb(mk_comb(or_op, xterm), y) in
  let bad_or_atom = mk_comb(atom_c, mk_comb(val_c, bad_or_word)) in
  let (bad_or_rows, bad_or_bounds) =
    cmr_q_linearise_word_ops [bad_or_atom] [] in
  ok "shld_mask64: non-mask word_or atom refused"
    (bad_or_rows = [] && bad_or_bounds = []);
  let word_c = rator mask_word in
  let bad_const = mk_comb(word_c, mk_numeral (Num.num_of_int 5)) in
  let bad_or2_word = mk_comb(mk_comb(or_op, xterm), bad_const) in
  let bad_or2_atom = mk_comb(atom_c, mk_comb(val_c, bad_or2_word)) in
  let (bad_or2_rows, bad_or2_bounds) =
    cmr_q_linearise_word_ops [bad_or2_atom] [] in
  ok "shld_mask64: non-high-mask constant word_or refused"
    (bad_or2_rows = [] && bad_or2_bounds = []);;

(* --- 4. Product-bound derivation in both orientations ---------------- *)

let () =
  let w64 = bridge_finty 64 in
  let mkval nm =
    let w = mk_var(nm, mk_type("word",[w64])) in
    let tyv = List.hd (tyvars (get_const_type "val")) in
    mk_comb(`int_of_num:num->int`,
      mk_comb(mk_const("val",[w64, tyv]), w)) in
  let H = mkval "h" and L = mkval "l" and U = mkval "u" and V = mkval "v" in
  let K = lit (cmr_q_pow2 64) in
  let sum = mk_binop `(+):int->int->int`
      (mk_binop `(*):int->int->int` K H) L in
  let prod = mk_binop `(*):int->int->int` U V in
  let eq_th = ASSUME (mk_eq(sum, prod)) in
  let facts = cmr_q_derive_product_bounds [eq_th] in
  ok "product_bounds: both orientations derived"
    (List.length facts = 2);
  ok "product_bounds: same equation hypothesis"
    (List.for_all (fun th -> hyp th = [concl eq_th]) facts);
  ok "product_bounds: linear upper bounds"
    (List.for_all (fun th ->
        List.for_all (fun s -> List.mem s [1;2;3]) (stamp_of th) &&
        let (l, r) = dest_binop `(<=):int->int->bool` (concl th) in
        bridge_lf_of_term l <> None && bridge_lf_of_term r <> None) facts);
  let facts_sym = cmr_q_derive_product_bounds [SYM eq_th] in
  ok "product_bounds: reversed equation also derives two"
    (List.length facts_sym = 2);
;;

(* --- 5. Quotient-envelope and correction kernel lemmas --------------- *)

let int_add_lit a b = mk_binop bridge_int_add_tm a b;;
let int_mul_lit a b = mk_binop bridge_int_mul_tm a b;;
let int_sub_lit a b = mk_binop `(-):int->int->int` a b;;
let int_neg_lit a = mk_comb(bridge_int_neg_tm,a);;
let int_lt_lit a b = mk_binop `(<):int->int->bool` a b;;
let int_le_lit a b = BRIDGE_INT_LE a b;;
let int_eq_lit a b = mk_eq(a,b);;
let conj_lit a b = mk_binop `(/\):bool->bool->bool` a b;;
let lit_n n = lit (Num.num_of_int n);;
let lit_pow2 n = lit (Num.power_num (Num.num_of_int 2) (Num.num_of_int n));;
let concrete_prove tm = prove(tm, CONV_TAC INT_REDUCE_CONV);;
let concrete_fails tm =
  try ignore(concrete_prove tm); false with _ -> true;;
let inst_check name lem args ant =
  try
    let ath = concrete_prove ant in
    let th = MP (ISPECL args lem) ath in
    let cok = try ignore(concrete_prove (concl th)); true with _ -> false in
    ok name (lemma_ok th && cok)
  with _ -> ok name false;;

let conj_list xs = list_mk_conj xs;;

let () =
  let envelope_lemmas =
    [CMQ_COND_WRAP_BOUND; CMQ_COND_WRAP_EQ; CMQ_COND_WRAP_GE;
     CMQ_HIGH_WORD_LT_BASE; CMQ_HIGH_WORD_LT_DIVIDEND;
     CMQ_QUOTIENT_RESIDUAL_DECOMP; CMQ_REM_ADD_ENVELOPE;
     CMQ_REM_SUB_ENVELOPE; CMQ_REM_EITHER_ENVELOPE;
     CMQ_INT_LT_OR_LE; CMQ_VAL_WORD_AND_LE; CMQ_VAL_WORD_ADD_AND_OR] in
  ok "envelope: zero hypotheses and bounded stamps"
    (List.for_all lemma_ok envelope_lemmas);
  let lt_or_le_ok =
    let th = SPECL [lit_n 5; lit_n 3] CMQ_INT_LT_OR_LE in
    let c = concl th in
    lemma_ok th &&
    (match c with
     | Comb(Comb(Const("\\/",_),_),_) ->
         (try ignore(prove(c, CONV_TAC INT_REDUCE_CONV)); true with _ -> false)
     | _ -> false) in
  ok "envelope: int_lt_or_le concrete disjunction" lt_or_le_ok;

  let zero = lit_n 0 and one = lit_n 1 in
  List.iter (fun bits ->
      let base = lit_pow2 bits in
      let base_m1 = int_sub_lit base one in
      let tmid = lit_n (bits - 3) in
      inst_check (Printf.sprintf "envelope%d: cond wrap bound" bits)
        CMQ_COND_WRAP_BOUND [tmid; base]
        (conj_list [int_le_lit one base; int_le_lit zero tmid; int_le_lit tmid base]);
      inst_check (Printf.sprintf "envelope%d: cond wrap bound at base" bits)
        CMQ_COND_WRAP_BOUND [base; base]
        (conj_list [int_le_lit one base; int_le_lit zero base; int_le_lit base base]);
      ok (Printf.sprintf "envelope%d: cond wrap bound rejects t>base" bits)
        (concrete_fails (conj_list
          [int_le_lit one base; int_le_lit zero (int_add_lit base one);
           int_le_lit (int_add_lit base one) base]));
      inst_check (Printf.sprintf "envelope%d: cond wrap eq" bits)
        CMQ_COND_WRAP_EQ [tmid; base]
        (conj_list [int_le_lit one base; int_lt_lit tmid base]);
      ok (Printf.sprintf "envelope%d: cond wrap eq rejects t=base" bits)
        (concrete_fails (conj_list [int_le_lit one base; int_lt_lit base base]));
      let tge = int_add_lit base (lit_n 5) in
      inst_check (Printf.sprintf "envelope%d: cond wrap ge" bits)
        CMQ_COND_WRAP_GE [tge; base]
        (conj_list [int_le_lit one base; int_le_lit base tge]);
      ok (Printf.sprintf "envelope%d: cond wrap ge rejects t<base" bits)
        (concrete_fails (conj_list
          [int_le_lit one base; int_le_lit base (int_sub_lit base one)]));
      let pnum = Num.sub_num (Num.power_num (Num.num_of_int 2)
          (Num.num_of_int bits)) (Num.num_of_int 5) in
      let p = lit pnum and cmax = base_m1 in
      let pm1 = int_sub_lit p one in
      let a = pm1 and c = cmax in
      let a_num = Num.sub_num pnum (Num.num_of_int 1) in
      let cnum = Num.sub_num (Num.power_num (Num.num_of_int 2)
          (Num.num_of_int bits)) (Num.num_of_int 1) in
      let full = Num.mult_num cnum a_num in
      let bnum = Num.power_num (Num.num_of_int 2) (Num.num_of_int bits) in
      let hnum = Num.quo_num full bnum
      and lnum = Num.mod_num full bnum in
      let h = lit hnum and l = lit lnum in
      inst_check (Printf.sprintf "envelope%d: high word lt base" bits)
        CMQ_HIGH_WORD_LT_BASE [h; l; a; c; p; base; cmax]
        (conj_list
          [int_lt_lit zero p; int_lt_lit p base; int_le_lit zero a;
           int_lt_lit a p; int_le_lit zero c; int_le_lit c cmax;
           int_le_lit one cmax; int_le_lit zero l;
           int_eq_lit (int_add_lit (int_mul_lit h base) l)
             (int_mul_lit c a)]);
      let cbad = int_add_lit cmax one in
      ok (Printf.sprintf "envelope%d: high word bound rejects c>cmax" bits)
        (concrete_fails (conj_list
          [int_lt_lit zero p; int_lt_lit p base; int_le_lit zero a;
           int_lt_lit a p; int_le_lit zero cbad; int_le_lit cbad cmax;
           int_le_lit one cmax; int_le_lit zero zero;
           int_eq_lit zero (int_mul_lit cbad a)]));
      let hd0 = lit_n 5 and ld0 = lit_n 7
      and dd0 = int_add_lit (int_mul_lit (lit_n 5) base) (lit_n 7)
      and cd0 = lit_n 9 in
      inst_check (Printf.sprintf "envelope%d: high word lt dividend" bits)
        CMQ_HIGH_WORD_LT_DIVIDEND [hd0; ld0; dd0; base; cd0]
        (conj_list
          [int_lt_lit zero base; int_le_lit zero ld0;
           int_eq_lit (int_add_lit (int_mul_lit hd0 base) ld0) dd0;
           int_le_lit dd0 (int_mul_lit cd0 (int_sub_lit base (lit_n 2)));
           int_le_lit one cd0]);
      ok (Printf.sprintf "envelope%d: high word lt dividend rejects huge D" bits)
        (concrete_fails (conj_list
          [int_lt_lit zero base; int_le_lit zero ld0;
           int_eq_lit (int_add_lit (int_mul_lit (int_add_lit cd0 one) base) ld0)
             dd0;
           int_le_lit dd0 (int_mul_lit cd0 (int_sub_lit base (lit_n 2)));
           int_le_lit one cd0]));
      let hd = lit_n 7 and ld = lit_n 11 and dd = lit_n 3
      and kd = lit_n 2 in
      let bd = int_add_lit p dd in
      inst_check (Printf.sprintf "envelope%d: quotient residual decomp" bits)
        CMQ_QUOTIENT_RESIDUAL_DECOMP [hd; ld; p; dd; bd; kd]
        (mk_eq(bd, int_add_lit p dd));
      let q = lit_n 7 in
      let two_p = int_mul_lit (lit_n 2) p in
      let check_add label r ant_ok =
        let ant = conj_list
          [int_lt_lit zero p; int_le_lit (int_neg_lit p) r;
           int_lt_lit r p] in
        if ant_ok then
          inst_check (Printf.sprintf "envelope%d: rem add %s" bits label)
            CMQ_REM_ADD_ENVELOPE [p; q; r] ant
        else
          ok (Printf.sprintf "envelope%d: rem add rejects %s" bits label)
            (concrete_fails ant) in
      let check_sub label r ant_ok =
        let ant = conj_list
          [int_lt_lit zero p; int_le_lit zero r; int_lt_lit r two_p] in
        if ant_ok then
          inst_check (Printf.sprintf "envelope%d: rem sub %s" bits label)
            CMQ_REM_SUB_ENVELOPE [p; q; r] ant
        else
          ok (Printf.sprintf "envelope%d: rem sub rejects %s" bits label)
            (concrete_fails ant) in
      let check_either label r ant_ok =
        let ant = conj_list
          [int_lt_lit zero p; int_le_lit (int_neg_lit p) r;
           int_lt_lit r two_p] in
        if ant_ok then
          inst_check (Printf.sprintf "envelope%d: rem either %s" bits label)
            CMQ_REM_EITHER_ENVELOPE [p; q; r] ant
        else
          ok (Printf.sprintf "envelope%d: rem either rejects %s" bits label)
            (concrete_fails ant) in
      check_add "-p" (int_neg_lit p) true;
      check_add "-1" (int_neg_lit one) true;
      check_add "0" zero true;
      check_add "p-1" pm1 true;
      check_add "p" p false;
      check_add "-p-1" (int_sub_lit (int_neg_lit p) one) false;
      check_sub "0" zero true;
      check_sub "p-1" pm1 true;
      check_sub "p" p true;
      check_sub "2p-1" (int_sub_lit two_p one) true;
      check_sub "-1" (int_neg_lit one) false;
      check_sub "2p" two_p false;
      check_either "-p" (int_neg_lit p) true;
      check_either "-1" (int_neg_lit one) true;
      check_either "0" zero true;
      check_either "p-1" pm1 true;
      check_either "p" p true;
      check_either "2p-1" (int_sub_lit two_p one) true;
      check_either "-p-1" (int_sub_lit (int_neg_lit p) one) false;
      check_either "2p" two_p false) [16; 64];;

(* --- 6. Generic word-and linearisation helper ------------------------- *)

let () =
  List.iter (fun bits ->
      let w = bridge_finty bits in
      let x = mk_var("x", mk_type("word",[w]))
      and y = mk_var("y", mk_type("word",[w])) in
      let inst_all lem =
        SPECL [x; y] (INST_TYPE [bridge_finty bits, `:N`] lem) in
      let conj = inst_all CMQ_VAL_WORD_AND_LE in
      let a1 = CONJUNCT1 conj and a2 = CONJUNCT2 conj in
      ok (Printf.sprintf "word_and%d: upper bounds lemma stamps" bits)
        (lemma_ok a1 && lemma_ok a2);
      let idth = inst_all CMQ_VAL_WORD_ADD_AND_OR in
      ok (Printf.sprintf "word_and%d: add_and_or identity stamp" bits)
        (lemma_ok idth && is_eq (concl idth));
      let atom = lhand (concl a1) in
      let (rows, facts) = cmr_q_word_and_linearise [atom] in
      ok (Printf.sprintf "word_and%d: one row and two leaf bounds" bits)
        (List.length rows = 1 && List.length facts = 2 &&
         List.for_all row_ok rows && List.for_all lemma_ok facts &&
         List.for_all (fun th ->
             match concl th with
             | Comb(Comb(Const("int_le",_),l),r) ->
                 bridge_lf_of_term l <> None &&
                 bridge_lf_of_term r <> None && aconv l atom
             | _ -> false) facts);
      let word_term = word_of_val_atom atom in
      let and_op = rator (rator word_term) in
      let atom_c = rator atom and val_c = rator (rand atom) in
      let theta = List.map (fun tv -> (bridge_finty bits, tv))
          (tyvars (get_const_type "word")) in
      let wconst = mk_comb(mk_const("word", theta), mk_numeral (Num.num_of_int 5)) in
      let bad_word = mk_comb(mk_comb(and_op, x), wconst) in
      let bad_atom = mk_comb(atom_c, mk_comb(val_c, bad_word)) in
      let (bad_rows, bad_facts) = cmr_q_word_and_linearise [bad_atom] in
      ok (Printf.sprintf "word_and%d: constant operand is left to mask rules" bits)
        (bad_rows = [] && bad_facts = [])) [16; 64];;

Printf.printf "BRIDGE_CMUL_QUOT_OK checks=%d failures=%d\n%!" !checks !failures;;
