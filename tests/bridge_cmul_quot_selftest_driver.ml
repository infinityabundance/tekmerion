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

Printf.printf "BRIDGE_CMUL_QUOT_OK checks=%d failures=%d\n%!" !checks !failures;;
