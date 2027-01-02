(* Driver for tests/t11_150_1_shared_completion_selftest.sh.
 *
 * The shell script prepends tests/bridge_fwd_cert_shim.ml and the blocks
 * between BEGIN/END FWD_CERT_STANDALONE and BEGIN/END FWD_WORD_STANDALONE
 * in tools/bridge_fwd_mont.ml (the latter contains the verbatim shared
 * WS_SAMPLER_STANDALONE block), so every assertion runs inside the real
 * HOL Light kernel.  All terms are abstract variables, generic widths and
 * small constants; no task, modulus, register or atom name appears.
 *
 * Checks:
 *   (a) shared exact completion turns previously partial propagated
 *       assignments into fully assigned, independently validated samples,
 *       including semantic word-operation validation and classification;
 *   (b) strict integral completion vs rational completion;
 *   (c) free variables are not fabricated by partial completion and are
 *       respected by relationship discovery;
 *   (d) invariant affine relationships in the exact rational row space with
 *       exact rational provenance, and rational-only vs integral distinction;
 *   (e) kernel-certified relation installation against source row theorems
 *       and certified fixed-atom equalities, with exact provenance;
 *   (f) deterministic repeated results, measurement printing toggle,
 *       split limit unchanged.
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
let eqi a b = mk_eq(a,b);;
let le a b = BRIDGE_INT_LE a b;;
let add_tm = `(+):int->int->int`;;
let mul_tm = `(*):int->int->int`;;
let mkadd a b = mk_binop add_tm a b;;
let mkmul a b = mk_binop mul_tm a b;;

let x = mk_var("tx", `:int`);;
let y = mk_var("ty", `:int`);;
let z = mk_var("tz", `:int`);;
let kfix = mk_var("tk", `:int`);;

let row c terms =
  (num c, List.map (fun (i,k) -> (i, num k)) terms);;
let all_some a =
  Array.for_all (fun v -> v <> None) a;;
let getv a i = match a.(i) with Some v -> v | None -> failwith "getv";;
let row_sum_zero rows va =
  Array.for_all (fun (c0, terms) ->
      List.fold_left (fun acc (i,k) ->
          Num.add_num acc (Num.mult_num k (getv va i))) c0 terms
      |> (fun s -> Num.eq_num s (num 0))) rows;;

let form_of_thm h =
  match fwd_elim_row_form h with
  | Some f -> f
  | None -> failwith "t11_150_1: linear int form expected";;

let form_is (xs,c) expected =
  let (ys,d) = expected in
  Num.eq_num c d &&
  List.length xs = List.length ys &&
  List.for_all (fun (a,k) ->
      Num.eq_num (bridge_lf_coeff a ys) k) xs &&
  List.for_all (fun (a,k) ->
      Num.eq_num (bridge_lf_coeff a xs) k) ys;;

let relation_exists rels coeffs rhs pred_ok =
  List.exists (fun (cs, r, prov, kind, int_ok) ->
      ignore prov; ignore kind;
      int_ok && Num.eq_num r rhs &&
      List.length cs = List.length coeffs &&
      List.for_all (fun (ai,k) ->
          List.exists (fun (a,k') -> a = ai && Num.eq_num k k') cs) coeffs &&
      pred_ok cs) rels;;

let contains sub s =
  let n = String.length sub and m = String.length s in
  let rec go j =
    if j + n > m then false
    else if String.sub s j n = sub then true
    else go (j + 1) in
  n = 0 || go 0;;

(* ------------------------------------------------------------------------- *)
(* (a) Shared exact completion and independent validation                     *)
(* ------------------------------------------------------------------------- *)

let () =
  let atoms = [|x; y; z|] in
  let rows = [| row (-4) [(0,1);(1,1)];
               row (-9) [(1,1);(2,2)] |] in
  let bounds = Array.make 3 (None, None) in
  let vals = [| Some(num 1); None; None |] in
  let res = ws_rref_complete atoms rows bounds vals ~rational:false ~seed:0 in
  ok "completion: previous partial assignment completes"
    (match res with Some vf -> all_some vf | None -> false);
  (match res with
   | None -> ()
   | Some vf ->
       ok "completion: exact rational/integral solution"
         (Num.eq_num (getv vf 0) (num 1) &&
          Num.eq_num (getv vf 1) (num 3) &&
          Num.eq_num (getv vf 2) (num 3));
       let cls = ws_classify_assignment atoms vf ~row_contrib:rows
           ~eff_bounds:bounds ~premise_terms:[] ~semantic_terms:[] in
       (* T11.152.3: empty evidence yields the honest integral abstraction. *)
       ok "completion: independently validated integer abstraction"
         (cls = Some ws_class_integer);
       ok "completion: row equations kernel-check on completed values"
         (row_sum_zero rows vf &&
          (let th1 = prove(eqi (mkadd (lit (num 1)) (lit (num 3))) (lit (num 4)),
                           CONV_TAC INT_REDUCE_CONV) in
           let th2 = prove(eqi (mkadd (lit (num 3))
                                 (mkmul (lit (num 2)) (lit (num 3))))
                            (lit (num 9)), CONV_TAC INT_REDUCE_CONV) in
           stamp_ok th1 && stamp_ok th2)));
  let bad_rows = [| row (-1) [(0,1);(1,1)];
                    row (-2) [(0,1);(1,1)] |] in
  ok "completion: inconsistent system fails closed"
    (ws_rref_complete atoms bad_rows bounds vals ~rational:false ~seed:0 = None);
;;

(* Strict integral vs rational completion. *)
let () =
  let atoms = [|x|] in
  let none_b = Array.make 1 (None, None) in
  let half_rows = [| row (-1) [(0,2)] |] in
  let vals = [| None |] in
  ok "strict: non-integral rational solution rejected when rational=false"
    (ws_rref_complete atoms half_rows none_b vals ~rational:false ~seed:0 = None);
  (match ws_rref_complete atoms half_rows none_b vals ~rational:true ~seed:0 with
   | None -> ok "rational: rational completion produced" false
   | Some vf ->
       let half = Num.div_num (num 1) (num 2) in
       ok "rational: exact half value and rational classification"
         (Num.eq_num (getv vf 0) half &&
          ws_classify_assignment atoms vf ~row_contrib:half_rows
            ~eff_bounds:none_b ~premise_terms:[] ~semantic_terms:[]
          = Some ws_class_rational));
  let int_rows = [| row (-2) [(0,2)] |] in
  match ws_rref_complete atoms int_rows none_b vals ~rational:false ~seed:0 with
  | Some vf ->
      let cls_empty = ws_classify_assignment atoms vf ~row_contrib:int_rows
          ~eff_bounds:none_b ~premise_terms:[] ~semantic_terms:[] in
      let cls_ev = ws_classify_assignment atoms vf ~row_contrib:int_rows
          ~eff_bounds:none_b
          ~premise_terms:[le (lit (num 0)) x]
          ~semantic_terms:[le (lit (num 1)) x] in
      ok "strict: integral solution accepted (empty evidence abstraction)"
        (Num.eq_num (getv vf 0) (num 1) &&
         cls_empty = Some ws_class_integer);
      ok "strict: validated semantic+premise evidence yields concrete"
        (cls_ev = Some ws_class_concrete)
  | None -> ok "strict: integral solution accepted" false
;;

(* Semantic word-operation validation and class separation. *)
let () =
  let w32 = mk_type("word", [finty 32]) in
  let xw = mk_var("sx", w32) and yw = mk_var("sy", w32) in
  let addw = mk_comb(mk_comb(inst_word1 "word_add" 32, xw), yw) in
  let xa = ws_mk_val_atom xw and ya = ws_mk_val_atom yw
  and aa = ws_mk_val_atom addw in
  let atoms = [|xa; ya; aa|] in
  let max32 = Num.sub_num (pow2 32) (num 1) in
  let bounds = Array.make 3 (Some(num 0), Some max32) in
  let vals = [| Some(num 2); None; None |] in
  let rows_ok = [| row (-5) [(0,1);(1,1)];
                   row (-5) [(2,1)] |] in
  (match ws_rref_complete atoms rows_ok bounds vals ~rational:false ~seed:0 with
   | None -> ok "word: completion with semantic word_add" false
   | Some vf ->
       ok "word: completion assigns operands and word result"
         (Num.eq_num (getv vf 1) (num 3) &&
          Num.eq_num (getv vf 2) (num 5));
       let cls_empty = ws_classify_assignment atoms vf ~row_contrib:rows_ok
           ~eff_bounds:bounds ~premise_terms:[] ~semantic_terms:[] in
       let cls_ev = ws_classify_assignment atoms vf ~row_contrib:rows_ok
           ~eff_bounds:bounds
           ~premise_terms:[le (lit (num 0)) xa]
           ~semantic_terms:[le (lit (num 2)) xa] in
       ok "word: empty evidence classification is integer abstraction"
         (cls_empty = Some ws_class_integer);
       ok "word: validated semantic+premise evidence classifies concrete"
         (cls_ev = Some ws_class_concrete));
  let rows_mismatch = [| row (-5) [(0,1);(1,1)];
                         row (-6) [(2,1)] |] in
  (match ws_rref_complete atoms rows_mismatch bounds vals
           ~rational:false ~seed:0 with
   | None -> ok "word: semantic mismatch distinguished as integer abstraction" false
   | Some vf ->
       let cls_empty = ws_classify_assignment atoms vf
           ~row_contrib:rows_mismatch ~eff_bounds:bounds
           ~premise_terms:[] ~semantic_terms:[] in
       let cls_ev = ws_classify_assignment atoms vf
           ~row_contrib:rows_mismatch ~eff_bounds:bounds
           ~premise_terms:[le (lit (num 0)) xa]
           ~semantic_terms:[le (lit (num 2)) xa] in
       ok "word: semantic mismatch is integer abstraction with or without evidence"
         (Num.eq_num (getv vf 2) (num 6) &&
          cls_empty = Some ws_class_integer &&
          cls_ev = Some ws_class_integer))
;;

(* ------------------------------------------------------------------------- *)
(* (b) Free-variable non-assignment, fallback and rational free variables     *)
(* ------------------------------------------------------------------------- *)

let () =
  let atoms = [|x; y|] in
  let bounds = Array.make 2 (Some(num 0), Some(num 1)) in
  let rows = [| row (-1) [(0,1);(1,1)] |] in
  let vals = [| None; None |] in
  (match ws_rref_partial_complete atoms rows vals with
   | Some vp ->
       ok "free: individual variables stay unassigned"
         (vp.(0) = None && vp.(1) = None)
   | None -> ok "free: individual variables stay unassigned" false);
  (match ws_rref_complete atoms rows bounds vals ~rational:false ~seed:0 with
   | Some vf ->
       ok "fallback: free variable chosen deterministically within bounds"
         (all_some vf && row_sum_zero rows vf);
       let vf2 = match ws_rref_complete atoms rows bounds vals
                          ~rational:false ~seed:0 with
         | Some v -> v | None -> failwith "fallback repeat" in
       ok "fallback: repeated completion identical"
         (Num.eq_num (getv vf 0) (getv vf2 0) &&
          Num.eq_num (getv vf 1) (getv vf2 1))
   | None -> ok "fallback: free variable chosen deterministically within bounds" false);
  (* free atom not in any row stays unassigned, relation only on determined atom *)
  let rows2 = [| row (-1) [(0,1)] |] in
  let atoms2 = [|x; y|] in
  let nb = Array.make 2 (None, None) in
  (match ws_rref_partial_complete atoms2 rows2 vals with
   | Some vp ->
       ok "free: isolated free atom stays unassigned; determined atom assigned"
         (vp.(0) = Some(num 1) && vp.(1) = None)
   | None -> ok "free: isolated free atom stays unassigned; determined atom assigned" false);
  let stats = ws_affine_relations atoms2 (Array.of_list [row (-1) [(0,1)]])
      nb vals ~max_pairs:32 ~max_relations:16 ~relevant:[0;1] in
  let (okf, inc, m, nr, rank, nullity, ncomp, sizes, nrel, rel_sizes,
       nrat, rels) = stats in
  ignore inc; ignore nr; ignore rel_sizes;
  ok "free: measurement rank/nullity/components"
    (okf && m = 2 && rank = 1 && nullity = 1 && ncomp = 2 &&
     sizes = [1;1] && nrel = 2 && rel_sizes = [1;1] && nrat = 0);
  ok "free: relation only on determined atom, none on free atom"
    (relation_exists rels [(0, num 1)] (num 1) (fun _ -> true) &&
     not (List.exists (fun (cs, _, _, _, _) ->
         List.exists (fun (ai,_) -> ai = 1) cs) rels));
  (* out-of-bounds free choice refused *)
  let ob = Array.make 2 (Some(num 5), Some(num 6)) in
  ok "fallback: out-of-bounds free completion refused"
    (ws_rref_complete atoms rows ob vals ~rational:false ~seed:0 = None)
;;

(* ------------------------------------------------------------------------- *)
(* (c) Invariant affine relationships and rational-vs-integral distinction    *)
(* ------------------------------------------------------------------------- *)

let () =
  let atoms = [|x; y; z|] in
  let rows = [| row (-3) [(0,1);(1,1);(2,1)];
               row (-1) [(0,1);(1,1);(2,-1)] |] in
  let nb = Array.make 3 (None, None) in
  let vals = [| None; None; None |] in
  let stats = ws_affine_relations atoms rows nb vals
      ~max_pairs:64 ~max_relations:32 ~relevant:[0;1;2] in
  let (okf, inc, m, nrows, rank, nullity, ncomp, sizes, nrel, rel_sizes,
       nrat, rels) = stats in
  ok "relations: exact rank/nullity/components"
    (okf && not inc && m = 3 && nrows = 2 && rank = 2 && nullity = 1 &&
     ncomp = 1 && sizes = [3] && nrel = 1 && rel_sizes = [3] && nrat = 0);
  ok "relations: recovered x+y=2 and z=1"
    (relation_exists rels [(0, num 1); (1, num 1)] (num 2) (fun _ -> true) &&
     relation_exists rels [(2, num 1)] (num 1) (fun _ -> true));
  let both_rows prov =
    List.exists (fun (ri,_) -> ri = 0) prov &&
    List.exists (fun (ri,_) -> ri = 1) prov in
  ok "relations: exact rational provenance uses both source rows"
    (List.for_all (fun (_, _, prov, _, _) -> both_rows prov)
       (List.filter (fun (cs,_,_,_,_) ->
            List.length cs > 0) rels));
  (* rational-only consequence 2x = 1 *)
  let rat_rows = [| row (-1) [(0,2)] |] in
  let rat_atoms = [|x|] in
  let rb = Array.make 1 (None, None) in
  let rstats = ws_affine_relations rat_atoms rat_rows rb [|None|]
      ~max_pairs:16 ~max_relations:16 ~relevant:[0] in
  let (_, _, _, _, _, _, _, _, _, _, rnrat, rrels) = rstats in
  ok "relations: rational-only consequence recorded, not integral"
    (rnrat >= 1 &&
     List.exists (fun (cs, r, _, _, int_ok) ->
         int_ok = false &&
         List.length cs = 1 && fst (List.hd cs) = 0 &&
         Num.eq_num r (Num.div_num (num 1) (num 2))) rrels &&
     not (relation_exists rrels [(0, num 1)] (num 1) (fun _ -> true)));
  (* integral consequence 2x = 2 *)
  let int_rows = [| row (-2) [(0,2)] |] in
  let istats = ws_affine_relations rat_atoms int_rows rb [|None|]
      ~max_pairs:16 ~max_relations:16 ~relevant:[0] in
  let (_, _, _, _, _, _, _, _, _, _, inrat, irels) = istats in
  ok "relations: integral consequence installed with integrality"
    (inrat = 0 && relation_exists irels [(0, num 1)] (num 1) (fun _ -> true))
;;

(* ------------------------------------------------------------------------- *)
(* (d) Kernel-certified relation installation and exact provenance            *)
(* ------------------------------------------------------------------------- *)

let () =
  let h0 = ASSUME (eqi (mkadd (mkadd x y) z) (lit (num 3))) in
  let h1 = ASSUME (eqi (mk_binop `(-):int->int->int` (mkadd x y) z)
                      (lit (num 1))) in
  let f0 = form_of_thm h0 and f1 = form_of_thm h1 in
  let (rels, stats, provs, failed) =
    fwd_wc_affine_relation_rows [(h0,f0); (h1,f1)] [] [x;y;z]
      ~relevant_atoms:[x;y;z] () in
  fwd_wc_measure_print "selftest" stats;
  let (okm, incm, mm, nrm, rankm, nullitym, ncompm, sizesm, nrelm,
       rel_sizesm, nratm, relsm) = stats in
  ignore rel_sizesm; ignore relsm;
  let sz l = String.concat "," (List.map string_of_int l) in
  Printf.printf
    "T11_150_1_MEASURE ok=%b inconsistent=%b unresolved=%d rows=%d rank=%d nullity=%d components=%d sizes=[%s] relevant_components=%d rational_only=%d relations=%d\n%!"
    okm incm mm nrm rankm nullitym ncompm (sz sizesm) nrelm nratm
    (List.length relsm);
  ok "cert: no certification failures"
    (failed = [] && rels <> []);
  let allowed = [concl h0; concl h1] in
  let hyp_ok th =
    stamp_ok th && List.for_all (fun h ->
        List.exists (aconv h) allowed) (hyp th) in
  ok "cert: all derived theorems kernel-checked with source hyps"
    (List.for_all (fun (th,_) -> hyp_ok th) rels);
  ok "cert: derived forms are invariant relations x+y=2 and z=1"
    (List.exists (fun (_,f) ->
        form_is f ([(x, num 1); (y, num 1)], num (-2))) rels &&
     List.exists (fun (_,f) ->
        form_is f ([(z, num 1)], num (-1))) rels);
  ok "cert: provenance names source rows and weights"
    (provs <> [] &&
     List.for_all (fun s -> String.length s > 0 && contains "rows=[" s) provs &&
     List.exists (fun s -> contains "0:" s && contains "1:" s) provs);
  (* determinism *)
  let (rels2, _, provs2, failed2) =
    fwd_wc_affine_relation_rows [(h0,f0); (h1,f1)] [] [x;y;z]
      ~relevant_atoms:[x;y;z] () in
  ok "cert: repeated relation recovery deterministic"
    (failed2 = [] && provs2 = provs &&
     List.length rels2 = List.length rels &&
     List.for_all2 (fun (t1,_) (t2,_) -> aconv (concl t1) (concl t2)) rels rels2);
  (* fixed-atom substitution certificate *)
  let lth = ASSUME (le (lit (num 5)) kfix) in
  let hth = ASSUME (le kfix (lit (num 5))) in
  let hrow = ASSUME (eqi (mkadd kfix x) (lit (num 8))) in
  let frow = form_of_thm hrow in
  let tbl = [(kfix, (Some(num 5, lth), Some(num 5, hth)))] in
  let (frels, fstats, fprovs, ffailed) =
    fwd_wc_affine_relation_rows [(hrow, frow)] tbl [kfix; x]
      ~relevant_atoms:[kfix; x] () in
  ignore fstats;
  let fallowed = [concl hrow; concl lth; concl hth] in
  ok "cert: fixed-atom substitution yields x=3"
    (ffailed = [] &&
     List.exists (fun (th,f) ->
         form_is f ([(x, num 1)], num (-3)) &&
         stamp_ok th &&
         List.for_all (fun h -> List.exists (aconv h) fallowed) (hyp th))
       frels);
  ok "cert: fixed-atom provenance names source and fixed rows"
    (fprovs <> [] && List.exists (fun s ->
         contains "rows=[" s && contains "fixed=[" s) fprovs);
  (* rational-only relation is not installed; integral one is *)
  let hrat = ASSUME (eqi (mkmul (lit (num 2)) x) (lit (num 1))) in
  let (rrels, rstats, rprovs, rfailed) =
    fwd_wc_affine_relation_rows [(hrat, form_of_thm hrat)] [] [x]
      ~relevant_atoms:[x] () in
  ignore rprovs;
  let (_, _, _, _, _, _, _, _, _, _, rnrat, _) = rstats in
  ok "cert: rational-only relation not installed"
    (rfailed = [] && rrels = [] && rnrat >= 1);
  let hz = ASSUME (eqi z (lit (num 1))) in
  let hxz = ASSUME (eqi (mkadd (mkmul (lit (num 2)) x) z) (lit (num 3))) in
  let (irels, istats, iprovs, ifailed) =
    fwd_wc_affine_relation_rows [(hxz, form_of_thm hxz); (hz, form_of_thm hz)]
      [] [x; z] ~relevant_atoms:[x; z] () in
  ignore istats; ignore iprovs;
  ok "cert: integral derived relation installed as x=1"
    (ifailed = [] &&
     List.exists (fun (th,f) ->
         form_is f ([(x, num 1)], num (-1)) && stamp_ok th) irels);
  (* split limit unchanged and toggle observable *)
  ok "unchanged: split limit remains 4" (fwd_split_limit = 4);
  let env_is name =
    try Sys.getenv name = "1" with Not_found -> false in
  ok "toggle: stat and measure enable flags match environment"
    (fwd_stat_enabled = env_is "TEKMERION_FWD_STATS" &&
     fwd_wc_measure_enabled () = env_is "TEKMERION_FWD_WC_MEASURE");
;;

Printf.printf "T11_150_1_COMPLETION_KERNEL checks=%d failures=%d\n%!" !checks !failures;;
