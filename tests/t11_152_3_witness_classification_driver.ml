(* Driver for tests/t11_152_3_witness_classification_selftest.sh.
 *
 * The shell script prepends tests/bridge_fwd_cert_shim.ml, the blocks between
 * BEGIN/END FWD_CERT_STANDALONE and BEGIN/END FWD_WORD_STANDALONE in
 * tools/bridge_fwd_mont.ml (the latter contains the verbatim shared
 * WS_SAMPLER_STANDALONE block and its production hook assignment), and the
 * cached completion/classifier mirror up to fwd_wc_sim_samples_of.  Every
 * assertion therefore runs inside the real HOL Light kernel.
 *
 * Checks the T11.152.3 evidence-gated witness classification contract:
 *   (a) complete integral assignment satisfying equations/bounds with empty
 *       premise/semantic lists => ws_class_integer, never concrete;
 *   (b) the same assignment with non-empty validated premise and semantic
 *       terms => ws_class_concrete (including a word-consistent witness);
 *   (c) false/unsatisfied semantic or premise terms => not concrete (semantic
 *       false downgrades to ws_class_integer, premise false rejects);
 *   (d) word-semantic mismatch => ws_class_integer, never concrete;
 *   (e) rational assignment with empty evidence => ws_class_rational;
 *   (f) cached fwd_wc_classify_assignment_fast agrees with the shared
 *       ws_classify_assignment on every case (value, class and failure tag);
 *   (g) determinism of classification and failure tags.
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

let num = Num.num_of_int;;
let pow2 k = Num.power_num (num 2) (num k);;
let finty bits = mk_finty (Num.num_of_int bits);;
let inst_word1 name bits =
  let theta = List.map (fun tv -> (finty bits, tv))
      (tyvars (get_const_type name)) in
  mk_const(name, theta);;
let stamp_ok th =
  List.for_all (fun s -> List.mem s [1;2;3]) (stamp_of th);;
let lit k = bridge_int_lit k;;
let le a b = BRIDGE_INT_LE a b;;
let eqi a b = mk_eq(a,b);;
let add_tm = `(+):int->int->int`;;
let mkadd a b = mk_binop add_tm a b;;

let x = mk_var("tx", `:int`);;
let y = mk_var("ty", `:int`);;
let row c terms =
  (num c, List.map (fun (i,k) -> (i, num k)) terms);;

(* Run both the shared classifier and the cached mirror, assert agreement and
   the expected outcome (including the failure tag), and return the class. *)
let classify_both label atoms vals rows bounds premise semantic expected =
  let find_idx = ws_make_term_index atoms in
  let shared =
    ws_classify_assignment atoms vals ~row_contrib:rows
      ~eff_bounds:bounds ~premise_terms:premise ~semantic_terms:semantic in
  let shared_fail = !ws_fail_info in
  let cached =
    fwd_wc_classify_assignment_fast find_idx atoms vals ~row_contrib:rows
      ~eff_bounds:bounds ~premise_terms:premise ~semantic_terms:semantic in
  let cached_fail = !ws_fail_info in
  ok ("agree " ^ label)
    (shared = cached && shared_fail = cached_fail);
  ok ("expected " ^ label) (shared = expected);
  shared;;

let () =
  let half = Num.div_num (num 1) (num 2) in
  (* (a) integral assignment satisfying equations+bounds, empty evidence. *)
  let atoms_xy = [|x; y|] in
  let rows_xy = [| row (-5) [(0,1);(1,1)] |] in
  let bounds_xy = [| (Some(num 0), Some(num 10));
                     (Some(num 0), Some(num 10)) |] in
  let vals_xy = [| Some(num 2); Some(num 3) |] in
  let cls_a = classify_both "a/empty-evidence integral => abstraction"
      atoms_xy vals_xy rows_xy bounds_xy [] []
      (Some ws_class_integer) in
  ok "a: empty evidence never concrete"
    (cls_a <> Some ws_class_concrete);

  (* (b) same assignment with validated premise and semantic terms. *)
  let premise_ok = [le (lit (num 0)) x] in
  let semantic_ok = [le (lit (num 2)) x] in
  classify_both "b/validated premise+semantic => concrete"
    atoms_xy vals_xy rows_xy bounds_xy premise_ok semantic_ok
    (Some ws_class_concrete) |> ignore;

  (* (c) false semantic term downgrades to integer abstraction; false premise
     term is refused (the existing contract for an unsatisfied premise). *)
  let semantic_false = [le (lit (num 4)) x] in
  classify_both "c/false semantic => integer abstraction (not concrete)"
    atoms_xy vals_xy rows_xy bounds_xy premise_ok semantic_false
    (Some ws_class_integer) |> ignore;
  let premise_false = [le (lit (num 4)) x] in
  classify_both "c/false premise => rejected"
    atoms_xy vals_xy rows_xy bounds_xy premise_false semantic_ok
    None |> ignore;

  (* (d) word-semantic mismatch: integral linear assignment satisfies the rows
     and bounds, but word_add(2,3)=5 while the atom is 6, so it is never
     concrete even with evidence supplied. *)
  let mask32 = Num.sub_num (pow2 32) (num 1) in
  let w32 = mk_type("word",[finty 32]) in
  let xw = mk_var("sx", w32) and yw = mk_var("sy", w32) in
  let addw = mk_comb(mk_comb(inst_word1 "word_add" 32, xw), yw) in
  let xa = ws_mk_val_atom xw and ya = ws_mk_val_atom yw
  and aa = ws_mk_val_atom addw in
  let atoms_w = [|xa; ya; aa|] in
  let bounds_w = Array.make 3 (Some(num 0), Some mask32) in
  let vals_mismatch = [| Some(num 2); Some(num 3); Some(num 6) |] in
  let rows_mismatch = [| row (-5) [(0,1);(1,1)];
                         row (-6) [(2,1)] |] in
  classify_both "d/word mismatch empty evidence => integer"
    atoms_w vals_mismatch rows_mismatch bounds_w [] []
    (Some ws_class_integer) |> ignore;
  classify_both "d/word mismatch with evidence => still integer"
    atoms_w vals_mismatch rows_mismatch bounds_w
    [le (lit (num 0)) xa] [le (lit (num 2)) xa]
    (Some ws_class_integer) |> ignore;
  (* word-consistent assignment with validated evidence is concrete. *)
  let vals_ok = [| Some(num 2); Some(num 3); Some(num 5) |] in
  let rows_ok = [| row (-5) [(0,1);(1,1)];
                   row (-5) [(2,1)] |] in
  classify_both "d/word consistent with evidence => concrete"
    atoms_w vals_ok rows_ok bounds_w
    [le (lit (num 0)) xa] [le (lit (num 2)) xa]
    (Some ws_class_concrete) |> ignore;

  (* (e) rational assignment with empty evidence => rational abstraction
     (and evidence cannot make a non-integral assignment concrete). *)
  let atoms_x = [|x|] in
  let rows_half = [| row (-1) [(0,2)] |] in
  let bounds_x = [| (None, None) |] in
  let vals_half = [| Some half |] in
  classify_both "e/rational empty evidence => rational abstraction"
    atoms_x vals_half rows_half bounds_x [] []
    (Some ws_class_rational) |> ignore;
  classify_both "e/rational with evidence => rational (not concrete)"
    atoms_x vals_half rows_half bounds_x
    [le (lit (num 0)) x] [le (lit (num 0)) x]
    (Some ws_class_rational) |> ignore;

  (* (f) determinism: repeated classification gives identical class and tag. *)
  let find_idx_xy = ws_make_term_index atoms_xy in
  let run_once () =
    let r = ws_classify_assignment atoms_xy vals_xy ~row_contrib:rows_xy
        ~eff_bounds:bounds_xy ~premise_terms:premise_ok
        ~semantic_terms:semantic_ok in
    let r2 = fwd_wc_classify_assignment_fast find_idx_xy atoms_xy vals_xy
        ~row_contrib:rows_xy ~eff_bounds:bounds_xy
        ~premise_terms:premise_ok ~semantic_terms:semantic_ok in
    (r, r2, !ws_fail_info) in
  let d1 = run_once () and d2 = run_once () in
  ok "g: deterministic classification and cached agreement" (d1 = d2);
  let run_empty () =
    let r = ws_classify_assignment atoms_xy vals_xy ~row_contrib:rows_xy
        ~eff_bounds:bounds_xy ~premise_terms:[] ~semantic_terms:[] in
    let fi = !ws_fail_info in
    (r, fi) in
  ok "g: deterministic empty-evidence abstraction"
    (run_empty () = run_empty () &&
     fst (run_empty ()) = Some ws_class_integer);

  (* Real HOL Light kernel checks of the assignment and its mismatch. *)
  let kernel_eq a b =
    stamp_ok (prove(eqi a b, CONV_TAC INT_REDUCE_CONV)) in
  ok "kernel: row 2 + 3 = 5 checks"
    (kernel_eq (mkadd (lit (num 2)) (lit (num 3))) (lit (num 5)));
  let mismatch_rejected =
    try ignore(kernel_eq (mkadd (lit (num 2)) (lit (num 3))) (lit (num 6)));
        false
    with _ -> true in
  ok "kernel: mismatched 2 + 3 = 6 is rejected"
    mismatch_rejected
;;

Printf.printf "T11_152_3_WITNESS_CLASS_KERNEL checks=%d failures=%d\n%!"
  !checks !failures;;
