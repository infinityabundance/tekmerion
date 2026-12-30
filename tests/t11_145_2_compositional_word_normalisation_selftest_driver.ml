(* Driver for tests/t11_145_2_compositional_word_normalisation_selftest.sh.
 *
 * The shell script prepends tests/bridge_cmul_cert_shim.ml and the block
 * between BEGIN/END CMR_QUOT_STANDALONE in tools/bridge_cmul.ml, so every
 * assertion runs inside the real HOL Light kernel.  All widths, shifts and
 * word constants are abstract or small generic values; no task, register,
 * modulus or atom name appears.  The checks cover:
 *   - zero-hypothesis kernel lemmas for complement, shifts, reconstruction,
 *     XOR/AND, subtraction borrow, negation and joins;
 *   - certified constant folding (degenerate zero word atoms, nested
 *     expressions, integer arithmetic, free-expression no-op);
 *   - compositional linearisation rows for each operation at widths 16 and 64,
 *     including shift boundary values k = 0, 1, N/2, N-1, N;
 *   - negative controls (invalid shift, closed operation atoms).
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

let row_form_of th =
  let t = concl th in
  if not (is_eq t) then None else
  match bridge_lf_of_term (lhand t), bridge_lf_of_term (rand t) with
  | Some l, Some r -> Some(bridge_lf_add l (bridge_lf_neg r))
  | _ -> None;;

let row_ok th =
  hyp th = [] && stamp_ok th && is_eq (concl th) &&
  (let (l, r) = dest_eq (concl th) in
   bridge_lf_of_term l <> None && bridge_lf_of_term r <> None);;

let form_coeff f a = bridge_lf_coeff a (fst f);;
let form_const f = snd f;;

let has_row rows pred =
  List.exists (fun th ->
      lemma_ok th &&
      match row_form_of th with Some f -> pred f | None -> false) rows;;

let has_bitval_coeff f v =
  let (xs, _) = f in
  List.exists (fun (a, k) ->
      Num.eq_num k v &&
      match a with
      | Comb(Const("int_of_num",_), Comb(Const("bitval",_), _)) -> true
      | _ -> false) xs;;

let head_const t =
  let rec go u = if is_comb u then go (rator u) else u in go t;;

let find_app name tm =
  let rec go t =
    if is_comb t &&
       (try fst (dest_const (head_const t)) = name with _ -> false)
    then t
    else if is_comb t then
      (try go (rator t) with Failure _ -> go (rand t))
    else failwith ("find_app: " ^ name) in
  go tm;;

let binary_op_of name tm =
  let app = find_app name tm in
  rator (rator app);;

let unary_op_of name tm =
  let app = find_app name tm in
  rator app;;

let val_atom_of_word w =
  let bits = bridge_word_width (type_of w) in
  let tyv = List.hd (tyvars (get_const_type "val")) in
  mk_comb(`int_of_num:num->int`,
    mk_comb(mk_const("val", [bridge_finty bits, tyv]), w));;

let val_atom_of_eq th =
  match concl th with
  | Comb(Comb(Const("=",_), lhs), _) -> lhs
  | _ -> failwith "expected equality";;

let word_of_val_atom atom =
  match atom with
  | Comb(Const("int_of_num",_), Comb(Const("val",_), w)) -> w
  | _ -> failwith "expected &(val w) atom";;

let word_const bits n =
  let theta = List.map (fun tv -> (bridge_finty bits, tv))
      (tyvars (get_const_type "word")) in
  mk_comb(mk_const("word", theta), mk_numeral n);;

let pow2 k = Num.power_num (Num.num_of_int 2) (Num.num_of_int k);;
let mask_of bits = Num.sub_num (pow2 bits) (Num.num_of_int 1);;

let fold_ok tm expected =
  try
    let th = cmr_q_word_const_fold_conv tm in
    let rhs = rand (concl th) in
    lemma_ok th && aconv (lhand (concl th)) tm &&
    (match bridge_lf_of_term rhs with
     | Some([], c) -> Num.eq_num c expected
     | _ -> false)
  with _ -> false;;

(* --- 1. Kernel lemma hygiene and satisfiable instantiations ---------- *)

let () =
  let lemmas = [CMQ_VAL_WORD_NOT_GEN; CMQ_MOD_POW_SHIFT;
                CMQ_VAL_SHL_SUBWORD_GEN_NUM; CMQ_VAL_SHL_SUBWORD_GEN;
                CMQ_VAL_SHL_USHR_RECON_NUM; CMQ_VAL_SHL_USHR_RECON;
                CMQ_VAL_WORD_ADD_AND_XOR_INT; CMQ_VAL_WORD_SUB_BORROW;
                CMQ_VAL_WORD_NEG_INT; CMQ_VAL_WORD_JOIN_INT] in
  ok "lemmas: zero hypotheses and bounded stamps"
    (List.for_all lemma_ok lemmas);
  List.iter (fun (bits, k) ->
      let w = bridge_finty bits in
      let x = mk_var("x", mk_type("word", [w])) in
      let ktm = mk_numeral (Num.num_of_int k) in
      let ths =
        [cmr_q_imp_inst bits CMQ_VAL_WORD_NOT_GEN [x];
         cmr_q_imp_inst bits CMQ_VAL_SHL_SUBWORD_GEN [x; ktm];
         cmr_q_imp_inst bits CMQ_VAL_SHL_USHR_RECON [x; ktm]] in
      ok (Printf.sprintf "instance_ok: width=%d k=%d" bits k)
        (List.for_all lemma_ok ths &&
         List.for_all (fun th -> is_eq (concl th)) ths))
    [(16, 0); (16, 1); (16, 8); (16, 15); (16, 16);
     (64, 0); (64, 1); (64, 32); (64, 63); (64, 64)];;

(* --- 2. Certified constant folding ---------------------------------- *)

let () =
  let bits = 64 in
  let w = bridge_finty bits in
  let x = mk_var("x", mk_type("word", [w])) in
  let m = mask_of bits in
  let ktm = mk_numeral (Num.num_of_int 32) in
  let xor_th = cmr_q_imp_inst bits CMQ_VAL_WORD_ADD_AND_XOR_INT [x; x] in
  let and_op = binary_op_of "word_and" (concl xor_th) in
  let xor_op = binary_op_of "word_xor" (concl xor_th) in
  let neg_th = cmr_q_imp_inst bits CMQ_VAL_WORD_NEG_INT [x] in
  let not_th = cmr_q_imp_inst bits CMQ_VAL_WORD_NOT_GEN [x] in
  let not_op = unary_op_of "word_not" (concl not_th) in
  let shl_th = cmr_q_norm_word_th
      (cmr_q_imp_inst bits CMQ_VAL_SHL_SUBWORD_GEN [x; ktm]) in
  let shl_op = binary_op_of "word_shl" (concl shl_th) in
  let subword_app = find_app "word_subword" (concl shl_th) in
  let subword_op = rator (rator subword_app) in
  let subword_pair = rand subword_app in
  let w0 = word_const bits (Num.num_of_int 0) in
  let wm = word_const bits (Num.sub_num m (Num.num_of_int 1)) in

  let zero_and = mk_comb(mk_comb(and_op, wm), w0) in
  ok "fold: degenerate zero word_and atom"
    (fold_ok (val_atom_of_word zero_and) (Num.num_of_int 0));
  let nested_zero =
    mk_comb(mk_comb(xor_op, mk_comb(mk_comb(and_op, wm), w0)), w0) in
  ok "fold: nested zero xor/and atom"
    (fold_ok (val_atom_of_word nested_zero) (Num.num_of_int 0));
  let zero_subword = mk_comb(mk_comb(subword_op, w0), subword_pair) in
  ok "fold: closed subword of word 0"
    (fold_ok (val_atom_of_word zero_subword) (Num.num_of_int 0));
  let one_w = word_const bits (Num.num_of_int 1) in
  let not_zero = mk_comb(not_op, w0) in
  ok "fold: complement of word 0"
    (fold_ok (val_atom_of_word not_zero) m);
  let shl_small =
    mk_comb(mk_comb(shl_op, one_w), mk_numeral (Num.num_of_int 3)) in
  ok "fold: closed shift by 3 (1 << 3 = 8)"
    (fold_ok (val_atom_of_word shl_small) (Num.num_of_int 8));
  let int_expr =
    mk_binop `(+):int->int->int`
      (mk_comb(`int_of_num:num->int`,
         mk_binop `(EXP):num->num->num`
           (mk_numeral (Num.num_of_int 2)) (mk_numeral (Num.num_of_int 4))))
      (bridge_int_lit (Num.num_of_int 3)) in
  ok "fold: closed integer arithmetic"
    (fold_ok int_expr (Num.num_of_int 19));
  let free_tm = val_atom_of_word (mk_comb(not_op, x)) in
  ok "fold: free expression is left unchanged"
    (try
       let th = cmr_q_word_const_fold_conv free_tm in
       hyp th = [] && aconv (lhand (concl th)) free_tm &&
       aconv (rand (concl th)) free_tm
     with _ -> false);
  ignore neg_th;;

(* --- 3. Compositional linearisation rows ---------------------------- *)

let () =
  List.iter (fun bits ->
      let w = bridge_finty bits in
      let x = mk_var("x", mk_type("word", [w]))
      and y = mk_var("y", mk_type("word", [w])) in
      let xa = val_atom_of_word x and ya = val_atom_of_word y in
      let m = mask_of bits in

      (* complement *)
      let not_th = cmr_q_imp_inst bits CMQ_VAL_WORD_NOT_GEN [x] in
      let not_atom = val_atom_of_eq not_th in
      let (nrows, _) = cmr_q_linearise_word_ops [not_atom] [] in
      ok (Printf.sprintf "linearise%d: complement row" bits)
        (List.for_all row_ok nrows &&
         has_row nrows (fun f ->
             Num.eq_num (form_coeff f not_atom) (Num.num_of_int 1) &&
             Num.eq_num (form_coeff f xa) (Num.num_of_int 1) &&
             Num.eq_num (form_const f) (Num.minus_num m)));

      (* negation with conditional bitval *)
      let neg_th = cmr_q_imp_inst bits CMQ_VAL_WORD_NEG_INT [x] in
      let neg_atom = val_atom_of_eq neg_th in
      let (grows, _) = cmr_q_linearise_word_ops [neg_atom] [] in
      ok (Printf.sprintf "linearise%d: negation borrow row" bits)
        (List.for_all row_ok grows &&
         has_row grows (fun f ->
             Num.eq_num (form_coeff f neg_atom) (Num.num_of_int 1) &&
             Num.eq_num (form_coeff f xa) (Num.num_of_int 1) &&
             Num.eq_num (form_const f) cmr_zero &&
             has_bitval_coeff f (Num.minus_num (pow2 bits))));

      (* XOR/AND *)
      let xor_th = cmr_q_imp_inst bits CMQ_VAL_WORD_ADD_AND_XOR_INT [x; y] in
      let xor_app = find_app "word_xor" (concl xor_th) in
      let and_app = find_app "word_and" (concl xor_th) in
      let xor_atom = val_atom_of_word xor_app in
      let and_atom = val_atom_of_word and_app in
      let (xrows, _) = cmr_q_linearise_word_ops [xor_atom] [] in
      ok (Printf.sprintf "linearise%d: xor/and affine row" bits)
        (List.for_all row_ok xrows &&
         has_row xrows (fun f ->
             Num.eq_num (form_coeff f xa) (Num.num_of_int 1) &&
             Num.eq_num (form_coeff f ya) (Num.num_of_int 1) &&
             Num.eq_num (form_coeff f and_atom)
               (Num.minus_num (Num.num_of_int 2)) &&
             Num.eq_num (form_coeff f xor_atom)
               (Num.minus_num (Num.num_of_int 1))));

      (* subtraction with certified borrow *)
      let sub_th = cmr_q_imp_inst bits CMQ_VAL_WORD_SUB_BORROW [x; y] in
      let sub_app = find_app "word_sub" (concl sub_th) in
      let sub_atom = val_atom_of_word sub_app in
      let (srows, _) = cmr_q_linearise_word_ops [sub_atom] [] in
      ok (Printf.sprintf "linearise%d: subtraction borrow row" bits)
        (List.for_all row_ok srows &&
         has_row srows (fun f ->
             Num.eq_num (form_coeff f sub_atom) (Num.num_of_int 1) &&
             Num.eq_num (form_coeff f xa)
               (Num.minus_num (Num.num_of_int 1)) &&
             Num.eq_num (form_coeff f ya) (Num.num_of_int 1) &&
             has_bitval_coeff f (Num.minus_num (pow2 bits))));

      (* shifts and complementary reconstruction *)
      List.iter (fun k ->
          let ktm = mk_numeral (Num.num_of_int k) in
          let shl_th = cmr_q_norm_word_th
              (cmr_q_imp_inst bits CMQ_VAL_SHL_SUBWORD_GEN [x; ktm]) in
          let recon_th = cmr_q_norm_word_th
              (cmr_q_imp_inst bits CMQ_VAL_SHL_USHR_RECON [x; ktm]) in
          let shl_atom = val_atom_of_eq shl_th in
          let subw_app = find_app "word_subword" (concl shl_th) in
          let subw_atom = val_atom_of_word subw_app in
          let ushr_app = find_app "word_ushr" (concl recon_th) in
          let ushr_nk_atom = val_atom_of_word ushr_app in
          let (krows, _) = cmr_q_linearise_word_ops [shl_atom] [] in
          ok (Printf.sprintf "linearise%d: shl row k=%d" bits k)
            (List.for_all row_ok krows &&
             has_row krows (fun f ->
                 Num.eq_num (form_coeff f shl_atom) (Num.num_of_int 1) &&
                 Num.eq_num (form_coeff f subw_atom)
                   (Num.minus_num (pow2 k)) &&
                 Num.eq_num (form_const f) cmr_zero));
          ok (Printf.sprintf "linearise%d: shift reconstruction k=%d" bits k)
            (has_row krows (fun f ->
                 Num.eq_num (form_coeff f xa) (pow2 k) &&
                 Num.eq_num (form_coeff f shl_atom)
                   (Num.minus_num (Num.num_of_int 1)) &&
                 Num.eq_num (form_coeff f ushr_nk_atom)
                   (Num.minus_num (pow2 bits))));
          let ushr_op = binary_op_of "word_ushr" (concl recon_th) in
          let ushr_word = mk_comb(mk_comb(ushr_op, x), ktm) in
          let ushr_atom = val_atom_of_word ushr_word in
          let (urows, _) = cmr_q_linearise_word_ops [ushr_atom] [] in
          ok (Printf.sprintf "linearise%d: ushr split row k=%d" bits k)
            (List.for_all row_ok urows &&
             (k = 0 ||
              has_row urows (fun f ->
                  Num.eq_num (form_coeff f xa) (Num.num_of_int 1) &&
                  Num.eq_num (form_coeff f ushr_atom)
                    (Num.minus_num (pow2 k))))))
        [0; 1; bits / 2; bits - 1; bits];

      (* join at mixed widths *)
      let bits1 = bits and bits2 = bits / 2 in
      let m1 = bridge_finty bits1 and m2 = bridge_finty bits2
      and m3 = bridge_finty (bits1 + bits2) in
      let v = mk_var("v", mk_type("word", [m1]))
      and u = mk_var("w", mk_type("word", [m2])) in
      let j0 = INST_TYPE [m1, `:M`; m2, `:N`; m3, `:P`]
          CMQ_VAL_WORD_JOIN_INT in
      let j0 = SPECL [v; u] j0 in
      let jth = cmr_q_norm_word_th
          (MP j0 (cmr_q_prove_num_side (fst (dest_imp (concl j0))))) in
      let jatom = val_atom_of_eq jth in
      let (jrows, _) = cmr_q_linearise_word_ops [jatom] [] in
      ok (Printf.sprintf "linearise%d: mixed-width join row" bits)
        (List.for_all row_ok jrows &&
         has_row jrows (fun f ->
             Num.eq_num (form_coeff f jatom) (Num.num_of_int 1) &&
             Num.eq_num (form_coeff f (val_atom_of_word v))
               (Num.minus_num (pow2 bits2)) &&
             Num.eq_num (form_coeff f (val_atom_of_word u))
               (Num.minus_num (Num.num_of_int 1))));

      (* negative control: shift past the word width is refused *)
      let ktm0 = mk_numeral (Num.num_of_int (bits / 2)) in
      let shl_th = cmr_q_imp_inst bits CMQ_VAL_SHL_SUBWORD_GEN [x; ktm0] in
      let shl_op = binary_op_of "word_shl" (concl shl_th) in
      let bad_shift =
        mk_comb(mk_comb(shl_op, x), mk_numeral (Num.num_of_int (bits + 1))) in
      let (bs_rows, bs_bounds) =
        cmr_q_linearise_word_ops [val_atom_of_word bad_shift] [] in
      ok (Printf.sprintf "linearise%d: shift past width refused" bits)
        (bs_rows = [] && bs_bounds = []);

      (* negative control: a closed operation atom adds no rows *)
      let xor_th = cmr_q_imp_inst bits CMQ_VAL_WORD_ADD_AND_XOR_INT [x; y] in
      let xor_op = binary_op_of "word_xor" (concl xor_th) in
      let closed_xor =
        mk_comb(mk_comb(xor_op, word_const bits (Num.num_of_int 1)),
                word_const bits (Num.num_of_int 2)) in
      let (cx_rows, cx_bounds) =
        cmr_q_linearise_word_ops [val_atom_of_word closed_xor] [] in
      ok (Printf.sprintf "linearise%d: closed xor atom refused" bits)
        (cx_rows = [] && cx_bounds = [])) [16; 64];;

Printf.printf "T11_145_2_WORD_NORM_OK checks=%d failures=%d\n%!" !checks !failures;;
