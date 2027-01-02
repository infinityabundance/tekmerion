(* Driver for tests/t11_147_2_witness_filtering_selftest.sh.
 *
 * The shell script prepends tests/bridge_cmul_cert_shim.ml and the block
 * between BEGIN/END CMR_QUOT_STANDALONE in tools/bridge_cmul.ml (which
 * contains the verbatim shared WS_SAMPLER_STANDALONE block and the
 * witness-filter core), so every assertion runs inside the real HOL Light
 * kernel.  It also checks that the shared block is byte-identical in
 * tools/bridge_fwd_mont.ml.  All terms are abstract variables, generic widths
 * and small constants; no task, register, modulus or atom name appears.
 *)

open Hol_lib;;

let failures = ref 0 and checks = ref 0;;
let ok name cond =
  incr checks;
  if cond then Printf.printf "OK %s\n%!" name
  else begin
    Printf.printf "FAIL %s\n%!" name;
    incr failures
  end;;

let stamp_ok th = List.for_all (fun s -> List.mem s [1;2;3]) (stamp_of th);;
let lemma_ok th = hyp th = [] && stamp_ok th;;
let env_is name = try Sys.getenv name = "1" with Not_found -> false;;

let num = Num.num_of_int;;
let pow2 k = Num.power_num (num 2) (num k);;
let finty bits = mk_finty (Num.num_of_int bits);;
let inst_word1 name bits =
  let theta = List.map (fun tv -> (finty bits, tv))
      (tyvars (get_const_type name)) in
  mk_const(name, theta);;

let inst_word_join hb lb rb =
  let tvs = tyvars (get_const_type "word_join") in
  let map = [("M", hb); ("N", lb); ("P", rb)] in
  let theta = List.map (fun tv ->
      (finty (List.assoc (dest_vartype tv) map), tv)) tvs in
  mk_const("word_join", theta);;

let word_const bits n =
  let theta = List.map (fun tv -> (finty bits, tv))
      (tyvars (get_const_type "word")) in
  mk_comb(mk_const("word", theta), mk_numeral n);;

let eval_word w =
  match ws_eval_num_lookup (fun _ -> None) (ws_val_term_of_word w) with
  | Some v -> v
  | None -> failwith "eval_word: WS_ATOM";;

(* ------------------------------------------------------------------------- *)
(* 1. Exact arbitrary-precision construction: word_join and mixed widths     *)
(* ------------------------------------------------------------------------- *)

let () =
  let wjoin_32_32_64 = inst_word_join 32 32 64 in
  let wj = mk_comb(mk_comb(wjoin_32_32_64, word_const 32 (num 3)),
                   word_const 32 (num 5)) in
  let expected = Num.add_num (Num.mult_num (num 3) (pow2 32)) (num 5) in
  ok "eval: word_join 32+32 -> 64 exact"
    (Num.eq_num (eval_word wj) expected);

  let wjoin_32_64_96 = inst_word_join 32 64 96 in
  let hmax = word_const 32 (Num.sub_num (pow2 32) (num 1)) in
  let lmax = word_const 64 (Num.sub_num (pow2 64) (num 1)) in
  let wj_mixed = mk_comb(mk_comb(wjoin_32_64_96, hmax), lmax) in
  let mask96 = Num.sub_num (pow2 96) (num 1) in
  ok "eval: mixed-width word_join 32+64 -> 96 (>64-bit) exact"
    (Num.eq_num (eval_word wj_mixed) mask96);

  let sub_term = `word_subword (word_join (word 3:32 word) (word 5:32 word):64 word) (32,32):32 word` in
  ok "eval: word_subword of word_join (mixed widths) "
    (Num.eq_num (eval_word sub_term) (num 3));

  let add128 = `word_add (word 340282366920938463463374607431768211455:128 word)
                          (word 1:128 word):128 word` in
  ok "eval: 128-bit word_add wraps exactly"
    (Num.eq_num (eval_word add128) cmr_zero);

  let mul128 = `word_mul (word 18446744073709551617:128 word)
                          (word 18446744073709551615:128 word):128 word` in
  let mask128 = Num.sub_num (pow2 128) (num 1) in
  ok "eval: 128-bit word_mul exact (exceeds Int64)"
    (Num.eq_num (eval_word mul128) mask128);

  let val90 = Num.add_num (pow2 90) (num 1) in
  let and_term = `word_and (word 79228162514264337593543950335:96 word)
                           (word 1237940039285380274899124225:96 word):96 word` in
  ok "eval: 96-bit word_and exact"
    (Num.eq_num (eval_word and_term) val90);
  let xor_self = `word_xor (word 79228162514264337593543950335:96 word)
                           (word 79228162514264337593543950335:96 word):96 word` in
  ok "eval: 96-bit word_xor self = 0"
    (Num.eq_num (eval_word xor_self) cmr_zero);
  let not0 = `word_not (word 0:96 word):96 word` in
  ok "eval: 96-bit word_not 0 = mask"
    (Num.eq_num (eval_word not0) mask96);
  let shl70 = `word_shl (word 1:96 word) 70:96 word` in
  ok "eval: 96-bit word_shl 70 = 2^70"
    (Num.eq_num (eval_word shl70) (pow2 70));
  let ushr70 = `word_ushr (word 1180591620717411303424:96 word) 70:96 word` in
  ok "eval: 96-bit word_ushr 70 = 1"
    (Num.eq_num (eval_word ushr70) (num 1));
  let neg1 = `word_neg (word 1:96 word):96 word` in
  ok "eval: 96-bit word_neg 1 = mask"
    (Num.eq_num (eval_word neg1) mask96);
  let sub01 = `word_sub (word 0:96 word) (word 1:96 word):96 word` in
  ok "eval: 96-bit word_sub 0 1 = mask"
    (Num.eq_num (eval_word sub01) mask96);
  let sub_mixed = `word_subword (word 1099511627775:64 word) (16,32):32 word` in
  ok "eval: mixed-width word_subword 64 -> 32"
    (Num.eq_num (eval_word sub_mixed) (num 16777215));

  (* Kernel-check the evaluator's closed values against HOL word reduction. *)
  let kernel_val name w expected =
    let goal = mk_eq(ws_val_term_of_word w, mk_numeral expected) in
    let th =
      try prove(goal, CONV_TAC (DEPTH_CONV DIMINDEX_CONV THENC
                                WORD_REDUCE_CONV))
      with _ -> failwith ("kernel_val: " ^ name) in
    ok ("kernel: " ^ name) (lemma_ok th && aconv (concl th) goal) in
  kernel_val "word_join 32+32 = 3*2^32+5" wj expected;
  kernel_val "128-bit add wraps" add128 cmr_zero;
  kernel_val "96-bit not" not0 mask96;
  kernel_val "mixed subword" sub_mixed (num 16777215);
;;

(* ------------------------------------------------------------------------- *)
(* 2. Shared deterministic solver, validation and class separation           *)
(* ------------------------------------------------------------------------- *)

let () =
  let w32_ty = mk_type("word",[finty 32]) in
  let x = mk_var("sx", w32_ty) and y = mk_var("sy", w32_ty) in
  let xa = ws_mk_val_atom x and ya = ws_mk_val_atom y in
  let flag = mk_var("sflag", `:bool`) in
  let fa = ws_mk_bitval_atom flag in
  let addw = mk_comb(mk_comb(inst_word1 "word_add" 32, x), y) in
  let adda = ws_mk_val_atom addw in
  let jw = mk_comb(mk_comb(inst_word_join 32 32 64, x), y) in
  let jwa = ws_mk_val_atom jw in
  let p32 = pow2 32 in
  let f1 = ([(xa, num 1); (ya, num 1); (adda, num (-1));
             (fa, Num.minus_num p32)], cmr_zero) in
  let f2 = ([(jwa, num 1); (xa, Num.minus_num p32);
             (ya, num (-1))], cmr_zero) in
  let atoms = [|xa; ya; adda; fa; jwa|] in
  let bounds = Array.make 5 (None, None) in
  let free_specs = [(0, ws_free_kind_word 32); (1, ws_free_kind_word 32)] in
  let premise_terms = [BRIDGE_INT_LE (bridge_int_lit cmr_zero) xa] in
  let semantic_terms = [BRIDGE_INT_LE (bridge_int_lit cmr_one) xa] in
  let batch = ws_sample_batch
      ~atoms ~rows:[f1; f2] ~bounds ~free_specs
      ~semantic_terms ~premise_terms ~n_samples:24
      ~allow_rref:true ~rational_samples:0 in
  Printf.printf
    "T11_147_2_MEASURE name=sample_batch valid=%d concrete=%d integer=%d rational=%d rej_bad=%d rej_partial=%d rej_verify=%d\n%!"
    (List.length (ws_batch_valid batch)) (ws_batch_concrete batch) (ws_batch_integer batch)
    (ws_batch_rational batch) (ws_batch_rejected_bad batch) (ws_batch_rejected_partial batch)
    (ws_batch_rejected_verify batch);
  ok "sample: concrete and integer classes both present"
    (ws_batch_concrete batch >= 16 && ws_batch_integer batch >= 1);
  let mask32 = Num.sub_num p32 (num 1) in
  let concrete_ok = ref true in
  let concrete_checked = ref 0 in
  List.iter (fun s ->
      if (ws_result_class s) = ws_class_concrete then begin
        incr concrete_checked;
        let vals = (ws_result_vals s) in
        let get i = Option.get vals.(i) in
        let xv = get 0 and yv = get 1 and av = get 2
        and fv = get 3 and jv = get 4 in
        let sum = Num.add_num xv yv in
        let expected_add = Num.mod_num sum p32 in
        let expected_flag = Num.quo_num sum p32 in
        let expected_join =
          Num.add_num (Num.mult_num p32 xv) yv in
        if not (Num.le_num (num 1) xv) then concrete_ok := false;
        if not (Num.eq_num av expected_add) then concrete_ok := false;
        if not (Num.eq_num fv expected_flag) then concrete_ok := false;
        if not (Num.eq_num jv expected_join) then concrete_ok := false;
        if not (Num.le_num cmr_zero av && Num.le_num av mask32) then
          concrete_ok := false
      end) (ws_batch_valid batch);
  ok "sample: concrete machine witnesses reconstruct add/carry/join"
    (!concrete_checked >= 16 && !concrete_ok);

  (* determinism: identical seed set gives identical assignments/classes *)
  let batch2 = ws_sample_batch
      ~atoms ~rows:[f1; f2] ~bounds ~free_specs
      ~semantic_terms ~premise_terms ~n_samples:24
      ~allow_rref:true ~rational_samples:0 in
  let same_batch a b =
    List.length (ws_batch_valid a) = List.length (ws_batch_valid b) &&
    List.for_all2 (fun sa sb ->
        (ws_result_class sa) = (ws_result_class sb) &&
        Array.for_all2 (fun va vb ->
            match va, vb with
            | Some x', Some y' -> Num.eq_num x' y'
            | None, None -> true
            | _ -> false) (ws_result_vals sa) (ws_result_vals sb))
      (ws_batch_valid a) (ws_batch_valid b) in
  ok "sample: deterministic replay"
    (same_batch batch batch2);

  (* explicit class separation via the validator *)
  let cbounds = [|
    (Some cmr_zero, Some mask32);
    (Some cmr_zero, Some mask32);
    (Some cmr_zero, Some mask32) |] in
  let v_atoms = [|xa; ya; adda|] in
  let rowc = [||] in
  (* T11.152.3: concrete requires independently validated non-empty premise
     and semantic evidence; empty evidence yields an honest abstraction. *)
  let classify vals =
    ws_classify_assignment v_atoms vals ~row_contrib:rowc
      ~eff_bounds:cbounds ~premise_terms:[] ~semantic_terms:[] in
  let classify_ev vals =
    ws_classify_assignment v_atoms vals ~row_contrib:rowc
      ~eff_bounds:cbounds
      ~premise_terms:[BRIDGE_INT_LE (bridge_int_lit cmr_zero) xa]
      ~semantic_terms:[BRIDGE_INT_LE (bridge_int_lit cmr_one) xa] in
  let classify_sem_false vals =
    ws_classify_assignment v_atoms vals ~row_contrib:rowc
      ~eff_bounds:cbounds
      ~premise_terms:[BRIDGE_INT_LE (bridge_int_lit cmr_zero) xa]
      ~semantic_terms:[BRIDGE_INT_LE (bridge_int_lit (num 10)) xa] in
  let classify_prem_false vals =
    ws_classify_assignment v_atoms vals ~row_contrib:rowc
      ~eff_bounds:cbounds
      ~premise_terms:[BRIDGE_INT_LE (bridge_int_lit (num 10)) xa]
      ~semantic_terms:[BRIDGE_INT_LE (bridge_int_lit cmr_one) xa] in
  let concrete_vals =
    [|Some (num 3); Some (num 5); Some (num 8)|] in
  let integer_vals =
    [|Some (num 3); Some (num 5); Some (num 7)|] in
  let half = Num.div_num cmr_one (num 2) in
  let rational_vals =
    [|Some half; Some cmr_zero; Some cmr_one|] in
  let invalid_vals =
    [|Some (Num.minus_num cmr_one); Some cmr_zero; Some cmr_zero|] in
  ok "classify: empty evidence integral assignment is integer abstraction"
    (classify concrete_vals = Some ws_class_integer &&
     classify concrete_vals <> Some ws_class_concrete);
  ok "classify: validated semantic+premise evidence yields concrete witness"
    (classify_ev concrete_vals = Some ws_class_concrete);
  ok "classify: word-semantics mismatch is integer abstraction even with evidence"
    (classify integer_vals = Some ws_class_integer &&
     classify_ev integer_vals = Some ws_class_integer);
  ok "classify: false semantic term downgrades concrete to integer abstraction"
    (classify_sem_false concrete_vals = Some ws_class_integer);
  ok "classify: false premise term is rejected"
    (classify_prem_false concrete_vals = None);
  ok "classify: rational abstraction"
    (classify rational_vals = Some ws_class_rational);
  ok "classify: out-of-bounds assignment rejected"
    (classify invalid_vals = None);

  (* rational family from exact RREF over a linear row *)
  let rform = ([(xa, num 2)], Num.minus_num cmr_one) in
  let rbatch = ws_sample_batch
      ~atoms:[|xa|] ~rows:[rform]
      ~bounds:[|(Some cmr_zero, Some mask32)|]
      ~free_specs:[] ~semantic_terms:[] ~premise_terms:[]
      ~n_samples:0 ~allow_rref:true ~rational_samples:2 in
  ok "sample: rational abstraction family from exact RREF"
    (ws_batch_rational rbatch >= 1 &&
     List.exists (fun s ->
         ws_result_class s = ws_class_rational &&
         match (ws_result_vals s).(0) with
         | Some v -> Num.eq_num v half
         | None -> false) (ws_batch_valid rbatch));
;;

(* ------------------------------------------------------------------------- *)
(* 3. Strategy envelopes and witness-directed core filtering                 *)
(* ------------------------------------------------------------------------- *)

let () =
  let v = mk_var("rv", `:int`) in
  let form = ([(v, num 1)], cmr_zero) in
  let lookup_of r _ = Some r in
  let p = num 7 in
  let violated r strat =
    let (lo, hi) = cmr_q_strategy_envelope p strat in
    ws_envelope_violated (lookup_of r) form lo hi in
  ok "envelope none: [0,p)"
    (not (violated (num 0) "none") && not (violated (num 6) "none") &&
     violated (num 7) "none" && violated (num (-7)) "none");
  ok "envelope add: [-p,p)"
    (not (violated (num (-7)) "add") && not (violated (num 6) "add") &&
     violated (num 7) "add" && violated (num (-8)) "add");
  ok "envelope sub: [0,2p)"
    (not (violated (num 0) "sub") && not (violated (num 13) "sub") &&
     violated (num 14) "sub" && violated (num (-7)) "sub");
  ok "envelope either: [-p,2p)"
    (not (violated (num (-7)) "either") &&
     not (violated (num 13) "either") &&
     violated (num 14) "either" && violated (num (-8)) "either");

  let b = mk_var("sb", `:bool`) in
  let ba = ws_mk_bitval_atom b in
  let cand = [(ba, 1, ([], cmr_zero))] in
  let run_filter pnum =
    cmr_q_witness_filter pnum ([(ba, num 1)], cmr_zero) cand
      ~rows:[] ~atoms:[ba] ~free_atoms:[ba]
      ~bounds:(fun _ -> (None, None))
      ~premise_terms:[BRIDGE_INT_LE (bridge_int_lit cmr_zero) ba]
      ~sem_terms:[BRIDGE_INT_LE (bridge_int_lit cmr_zero) ba] in
  let run_filter_empty pnum =
    cmr_q_witness_filter pnum ([(ba, num 1)], cmr_zero) cand
      ~rows:[] ~atoms:[ba] ~free_atoms:[ba]
      ~bounds:(fun _ -> (None, None))
      ~premise_terms:[] ~sem_terms:[] in
  let b1, ref1 = run_filter (num 1) in
  Printf.printf
    "T11_147_2_MEASURE name=filter p=1 valid=%d concrete=%d refuted=%d\n%!"
    (List.length (ws_batch_valid b1)) (ws_batch_concrete b1) (List.length ref1);
  ok "filter: p=1 refutes none/add, keeps sub/either"
    (List.exists (fun (i,s,cls,_) ->
         i = 0 && s = "none" && cls = ws_class_concrete) ref1 &&
     List.exists (fun (i,s,cls,_) ->
         i = 0 && s = "add" && cls = ws_class_concrete) ref1 &&
     not (List.exists (fun (_,s,_,_) -> s = "sub" || s = "either") ref1));
  let b2, ref2 = run_filter (num 2) in
  ok "filter: p=2 with 0/1 samples refutes nothing"
    (ref2 = [] && List.length (ws_batch_valid b2) >= 2);
  let _, ref_empty = run_filter_empty (num 1) in
  ok "filter: empty evidence refutations stay integer abstraction"
    (ref_empty <> [] &&
     List.exists (fun (i,s,cls,_) ->
         i = 0 && s = "none" && cls = ws_class_integer) ref_empty &&
     List.for_all (fun (_,_,cls,_) -> cls <> ws_class_concrete) ref_empty);

  let off_expected = env_is "T11_147_2_EXPECT_WITNESS_OFF" in
  ok "toggle: TEKMERION_CMR_WITNESS default on / off honoured"
    ((not !cmr_q_witness_enabled) = off_expected);
;;

Printf.printf "T11_147_2_WITNESS_KERNEL checks=%d failures=%d\n%!"
  !checks !failures;;
