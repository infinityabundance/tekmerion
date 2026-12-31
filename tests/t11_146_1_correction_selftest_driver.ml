(* Driver for tests/t11_146_1_correction_selftest.sh.
 *
 * The shell script prepends tests/bridge_cmul_cert_shim.ml and the block
 * between BEGIN/END CMR_QUOT_STANDALONE in tools/bridge_cmul.ml, so every
 * assertion runs inside the real HOL Light kernel.  All widths, shifts and
 * word constants are abstract or small generic values; no task, register,
 * modulus or atom name appears.  Checks:
 *   - zero-hypothesis kernel lemmas for the general constant-mask run
 *     decomposition and the valuation -> word equality bridge;
 *   - run parsing and certified row construction for multi-run masks at
 *     widths 16 and 64, both word_and orientations, including reuse of a
 *     shared word_ushr atom for a top-reaching run;
 *   - bounded certified bidirectional propagation between integer value
 *     equalities and word equalities with branch-local hypotheses preserved;
 *   - boundedness and negative controls.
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

let pow2 k = Num.power_num (Num.num_of_int 2) (Num.num_of_int k);;
let n2 k = Num.num_of_int k;;

let word_const bits n =
  let theta = List.map (fun tv -> (bridge_finty bits, tv))
      (tyvars (get_const_type "word")) in
  mk_comb(mk_const("word", theta), mk_numeral n);;

let word_var name bits =
  mk_var(name, mk_type("word", [bridge_finty bits]));;

let int_of_word_val_atom w =
  mk_comb(`int_of_num:num->int`, cmr_q_val_num_tm w);;

let mask_of_runs runs =
  List.fold_left (fun acc (s,l) ->
      Num.add_num acc
        (Num.mult_num (pow2 s) (Num.sub_num (pow2 l) (n2 1))))
    (n2 0) runs;;

let runs_int = function
  | Some rs -> rs
  | None -> [];;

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

let has_row rows pred =
  List.exists (fun th ->
      match row_form_of th with Some f -> pred f | None -> false) rows;;

(* --- 1. Kernel lemma hygiene ---------------------------------------- *)

let () =
  let lemmas = [CMQ_VAL_DIV_MOD_RUN; CMQ_LE_EXP2; CMQ_SUM_POW2_LT;
                CMQ_RUN_MASK_SUM; CMQ_VAL_BITS_OF_WORD;
                CMQ_RUN_INTERVAL_DISJOINT; CMQ_RUN_IMAGE_SUM;
                CMQ_RUN_UNION_SET; CMQ_RUN_BITS_SUM;
                CMQ_SUBSET_INTER_COMM; CMQ_VAL_WORD_AND_MASK_RUNS;
                CMQ_VAL_RUN_SUBWORD; CMQ_VAL_RUN_USHR;
                CMQ_VAL_SUBWORD_USHR; CMQ_WORD_EQ_OF_VAL;
                CMQ_VAL_WORD_AND_MASK_RUNS_SYM] in
  ok "lemmas: zero hypotheses and bounded stamps"
    (List.for_all lemma_ok lemmas);
  (* instantiations at both widths are well-formed *)
  List.iter (fun bits ->
      let x = word_var "x" bits in
      let s = mk_numeral (n2 0) and l = mk_numeral (n2 bits) in
      let th1 = cmr_q_imp_inst bits CMQ_VAL_RUN_SUBWORD [x; s; l] in
      let th2 = cmr_q_imp_inst bits CMQ_VAL_RUN_USHR [x; s; l] in
      let th3 = SPECL [x; mk_numeral (n2 0)]
          (INST_TYPE [bridge_finty bits, `:N`] CMQ_WORD_EQ_OF_VAL) in
      ok (Printf.sprintf "lemmas: instance width=%d" bits)
        (lemma_ok th1 && lemma_ok th2 && is_imp (concl th3)))
    [16; 64];;
  ignore CMQ_VAL_SUBWORD_USHR;;

(* --- 2. Constant mask run decomposition ------------------------------ *)

let () =
  let cases = [
      (16, [(0,2); (5,3); (10,5)]);
      (16, [(0,2); (5,11)]);
      (64, [(0,3); (16,5); (48,8)]);
      (64, [(4,60)]);
    ] in
  List.iter (fun (bits, runs) ->
      let m = mask_of_runs runs in
      ok (Printf.sprintf "mask_runs: parse bits=%d runs=%d" bits
            (List.length runs))
        (runs_int (cmr_q_mask_runs m bits) = runs);
      let x = word_var "x" bits in
      List.iter (fun const_left ->
          let andw =
            let maskw = word_const bits m in
            let op = cmr_q_const_ty "word_and" (bridge_finty bits) in
            if const_left then mk_comb(mk_comb(op, maskw), x)
            else mk_comb(mk_comb(op, x), maskw) in
          let atom = int_of_word_val_atom andw in
          let label = Printf.sprintf "bits=%d runs=%d left=%b"
              bits (List.length runs) const_left in
          match cmr_q_mask_runs_row atom x m const_left with
          | None ->
              ok (Printf.sprintf "mask_row: built %s" label) false
          | Some(th, rs) ->
              let rhs_lf = match bridge_lf_of_term (rand (concl th)) with
                | Some lf -> lf | None -> ([], Num.minus_num (n2 1)) in
              let shared_of (s,l) =
                if s = 0 then cmr_q_mask_runs_to_terms x bits s l
                else if s + l = bits then cmr_q_word_ushr_tm x bits s
                else cmr_q_mask_runs_to_terms x bits s l in
              let coeffs_ok = List.for_all (fun (s,l) ->
                  let a = int_of_word_val_atom (shared_of (s,l)) in
                  Num.eq_num (bridge_lf_coeff a (fst rhs_lf)) (pow2 s)) runs in
              let no_fresh = List.for_all (fun (a,_) ->
                  List.for_all (fun v -> aconv v x) (frees a)) (fst rhs_lf) in
              let const_zero = Num.eq_num (snd rhs_lf) (n2 0) in
              let ushr_expected = List.exists
                  (fun (s,l) -> s > 0 && s + l = bits) runs in
              let ushr_present = cmr_q_find_app_const "word_ushr"
                  (concl th) <> None in
              ok (Printf.sprintf "mask_row: certified shape %s" label)
                (is_eq (concl th) && aconv (lhand (concl th)) atom &&
                 hyp th = [] && stamp_ok th &&
                 runs_int (Some rs) = runs &&
                 coeffs_ok && no_fresh && const_zero);
              ok (Printf.sprintf "mask_row: shared atoms %s" label)
                (ushr_present = ushr_expected);
              (* wiring through the linearisation entry point *)
              let (rows, _) = cmr_q_linearise_word_ops [atom] [] in
              ok (Printf.sprintf "mask_row: linearise wiring %s" label)
                (List.for_all row_ok rows &&
                 has_row rows (fun f ->
                     Num.eq_num (bridge_lf_coeff atom (fst f)) (n2 1)) &&
                 List.exists (fun th ->
                     aconv (lhand (concl th)) atom) rows))
            [true; false])
    cases;

  (* negative controls *)
  ok "mask_runs: zero mask refused"
    (cmr_q_mask_runs (n2 0) 16 = None);
  ok "mask_runs: high bit past width refused"
    (cmr_q_mask_runs (pow2 16) 16 = None);
  let x16 = word_var "x" 16 in
  let bad_mask = Num.add_num (pow2 16) (n2 1) in
  ok "mask_row: high mask bits refused"
    (cmr_q_mask_runs_row (int_of_word_val_atom x16) x16 bad_mask true = None);
  ok "mask_row: plain atom refused"
    (cmr_q_mask_runs_row (int_of_word_val_atom x16) x16 (n2 3) true = None);;

(* --- 3. Valuation <-> word equality propagation --------------------- *)

let () =
  List.iter (fun bits ->
      let x = word_var "x" bits in
      let vx = int_of_word_val_atom x in
      let n = n2 5 in
      let c5 = mk_comb(`int_of_num:num->int`, mk_numeral n) in
      let w5 = word_const bits n in
      let tm_val = mk_eq(vx,c5) in
      let th_val = ASSUME tm_val in
      let label = Printf.sprintf "width=%d" bits in

      (* valuation -> word equality *)
      (match cmr_q_val_eq_to_word_eq th_val with
       | Some(w, nn, weq) ->
           ok (Printf.sprintf "val2word: derived %s" label)
             (aconv w x && aconv nn (mk_numeral n) &&
              is_eq (concl weq) &&
              aconv (lhand (concl weq)) x &&
              aconv (rand (concl weq)) w5 &&
              hyp weq = [tm_val] && stamp_ok weq)
       | None -> ok (Printf.sprintf "val2word: derived %s" label) false);

      (* reversed orientation *)
      let tm_rev = mk_eq(c5,vx) in
      let th_rev = ASSUME tm_rev in
      (match cmr_q_val_eq_to_word_eq th_rev with
       | Some(_, _, weq) ->
           ok (Printf.sprintf "val2word: reversed %s" label)
             (aconv (rand (concl weq)) w5 &&
              hyp weq = [tm_rev] && stamp_ok weq)
       | None -> ok (Printf.sprintf "val2word: reversed %s" label) false);

      (* non-valuation input refused *)
      (match cmr_q_val_eq_to_word_eq (ASSUME (mk_eq(x,w5))) with
       | None -> ok (Printf.sprintf "val2word: malformed refused %s" label)
                   true
       | Some _ -> ok (Printf.sprintf "val2word: malformed refused %s" label)
                     false);

      (* word equality -> valuation *)
      let tm_w = mk_eq(x,w5) in
      let th_w = ASSUME tm_w in
      (match cmr_q_word_eq_to_int_val_eq th_w with
       | Some ieq ->
           ok (Printf.sprintf "word2val: derived %s" label)
             (is_eq (concl ieq) &&
              aconv (lhand (concl ieq)) vx &&
              (match bridge_lf_of_term (rand (concl ieq)) with
               | Some([], c) -> Num.eq_num c n
               | _ -> false) &&
              hyp ieq = [tm_w] && stamp_ok ieq)
       | None -> ok (Printf.sprintf "word2val: derived %s" label) false);

      (* reversed word equality orientation *)
      let tm_wr = mk_eq(w5,x) in
      let th_wr = ASSUME tm_wr in
      (match cmr_q_word_eq_to_int_val_eq th_wr with
       | Some ieq ->
           ok (Printf.sprintf "word2val: reversed %s" label)
             (aconv (lhand (concl ieq)) vx &&
              hyp ieq = [tm_wr] && stamp_ok ieq)
       | None -> ok (Printf.sprintf "word2val: reversed %s" label) false);

      (* negative control: word equality with two free words is not folded *)
      let y = word_var "y" bits in
      (match cmr_q_word_eq_to_int_val_eq (ASSUME (mk_eq(x,y))) with
       | None -> ok (Printf.sprintf "word2val: free rhs refused %s" label) true
       | Some _ -> ok (Printf.sprintf "word2val: free rhs refused %s" label) false))
    [16; 64];;

(* --- 4. Bounded bidirectional feedback loop ------------------------- *)

let () =
  let bits = 16 in
  let x = word_var "x" bits in
  let vx = int_of_word_val_atom x in
  let n = n2 5 in
  let w5 = word_const bits n in
  let tm_val = mk_eq(vx,(mk_comb(`int_of_num:num->int`, mk_numeral n))) in
  let th_val = ASSUME tm_val in
  let lf_val = match cmr_q_lf_of_eq_th th_val with
    | Some f -> f | None -> failwith "driver: lf of valuation" in
  let rows0 = [(th_val, lf_val)] in
  let ushr_w = mk_comb(mk_comb(cmr_q_const_ty "word_ushr" (bridge_finty bits), x),
                       mk_numeral (n2 4)) in
  let atom_ushr = int_of_word_val_atom ushr_w in
  let (rows1, extra1) = cmr_q_feedback_pass 3 12 [atom_ushr] rows0 [] in

  let hyps_ok th =
    stamp_ok th &&
    List.for_all (fun h -> aconv h tm_val) (hyp th) in
  let derived_fold = List.exists (fun (th,_) ->
      is_eq (concl th) && aconv (lhand (concl th)) atom_ushr &&
      (match bridge_lf_of_term (rand (concl th)) with
       | Some([], _) -> true | _ -> false) &&
      hyps_ok th && hyp th = [tm_val]) rows1 in
  ok "feedback: valuation folds dependent shifted atom"
    (List.length rows1 > List.length rows0 && derived_fold);
  let derived_word = List.exists (fun th ->
      is_eq (concl th) && aconv (concl th) (mk_eq(x,w5)) &&
      hyps_ok th && hyp th = [tm_val]) extra1 in
  ok "feedback: valuation yields certified word equality"
    (List.length extra1 > 0 && derived_word);

  (* word -> integer direction *)
  let tm_w = mk_eq(x,w5) in
  let th_w = ASSUME tm_w in
  let (rows2, _) = cmr_q_feedback_pass 3 12 [] [] [th_w] in
  let derived_val = List.exists (fun (th,_) ->
      is_eq (concl th) && aconv (lhand (concl th)) vx &&
      (match bridge_lf_of_term (rand (concl th)) with
       | Some([], c) -> Num.eq_num c n
       | _ -> false) &&
      stamp_ok th && hyp th = [tm_w]) rows2 in
  ok "feedback: word equality yields certified valuation"
    (List.length rows2 > 0 && derived_val);

  (* boundedness: zero rounds or zero new facts changes nothing *)
  let unchanged r e rows e0 =
    List.length r = List.length rows && List.length e = List.length e0 &&
    List.for_all2 (fun (t,_) (t',_) -> aconv (concl t) (concl t')) r rows &&
    List.for_all2 (fun t t' -> aconv (concl t) (concl t')) e e0 in
  let (r3, e3) = cmr_q_feedback_pass 0 12 [atom_ushr] rows0 [] in
  ok "feedback: zero rounds bounded"
    (unchanged r3 e3 rows0 []);
  let (r4, e4) = cmr_q_feedback_pass 3 0 [atom_ushr] rows0 [] in
  ok "feedback: zero new-fact budget bounded"
    (unchanged r4 e4 rows0 []);

  (* determinism: repeated runs produce identical conclusions *)
  let (rows5, extra5) = cmr_q_feedback_pass 3 12 [atom_ushr] rows0 [] in
  let same_list a b =
    List.length a = List.length b &&
    List.for_all2 (fun (t,_) (t',_) -> aconv (concl t) (concl t')) a b in
  ok "feedback: deterministic repetition"
    (same_list rows1 rows5 &&
     List.length extra1 = List.length extra5 &&
     List.for_all2 (fun t t' -> aconv (concl t) (concl t')) extra1 extra5);;

Printf.printf "T11_146_1_CORRECTION_KERNEL checks=%d failures=%d\n%!"
  !checks !failures;;
