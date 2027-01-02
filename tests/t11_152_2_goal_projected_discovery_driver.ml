(* Driver for tests/t11_152_2_goal_projected_discovery_selftest.sh.
 *
 * The shell script prepends tests/bridge_fwd_cert_shim.ml and the blocks
 * between BEGIN/END FWD_CERT_STANDALONE and BEGIN/END FWD_WORD_STANDALONE in
 * tools/bridge_fwd_mont.ml (the latter contains the verbatim shared
 * WS_SAMPLER_STANDALONE block with T11.152.2 goal-projected analysis and the
 * forward-Montgomery projection wrapper).  Every assertion therefore runs
 * inside the real HOL Light kernel.
 *
 * Checks:
 *   (a) larger system with irrelevant free directions: projected rank r_P is
 *       strictly less than total nullity with the exact expected values;
 *   (b) projected invariant basis on relevant atoms with exact provenance,
 *       and honest rank-modulo-existing-row-space independence (relations
 *       implied by existing rows do not increase the rank count);
 *   (c) binary conditional dependencies (equality and complement) discovered
 *       on relevant 0/1 atoms; an irrelevant-atom-only relation is not
 *       miscounted as restricting projected freedom;
 *   (d) modular/integrality restriction from gcd (2x+y=7 gives y=1 mod 2),
 *       plus a modular restriction from a combination of rows, and the
 *       rational-only consequence distinguished from an integer identity;
 *   (e) determinism and caps (oversized inputs fail closed with a cap tag,
 *       no exception escape);
 *   (f) forward-Montgomery integration through fwd_wc_affine_relation_rows
 *       and fwd_wc_affine_projection_rows with real kernel certification,
 *       exact conclusions, fixed-atom fwd_prove_imps substitution, and
 *       proportional-form deduplication.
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
let finty bits = mk_finty (Num.num_of_int bits);;
let stamp_ok th =
  List.for_all (fun s -> List.mem s [1;2;3]) (stamp_of th);;
let lit k = bridge_int_lit k;;
let le a b = BRIDGE_INT_LE a b;;
let eqi a b = mk_eq(a,b);;
let add_tm = `(+):int->int->int`;;
let mul_tm = `(*):int->int->int`;;
let sub_tm = `(-):int->int->int`;;
let mkadd a b = mk_binop add_tm a b;;
let mkmul a b = mk_binop mul_tm a b;;
let mksub a b = mk_binop sub_tm a b;;

let x = mk_var("tx", `:int`);;
let y = mk_var("ty", `:int`);;
let z = mk_var("tz", `:int`);;
let w = mk_var("tw", `:int`);;
let u = mk_var("tu", `:int`);;
let v = mk_var("tv", `:int`);;
let kfix = mk_var("tkfix", `:int`);;

let row c terms =
  (num c, List.map (fun (i,k) -> (i, num k)) terms);;

let form_of_thm h =
  match fwd_elim_row_form h with
  | Some f -> f
  | None -> failwith "t11_152_2: linear int form expected";;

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

let mod_exists mods coeffs rhs modulus =
  List.exists (fun (cs, r, d, wn, sp) ->
      ignore wn; ignore sp;
      Num.eq_num r rhs && Num.eq_num d modulus &&
      List.length cs = List.length coeffs &&
      List.for_all (fun (ai,k) ->
          List.exists (fun (a,k') -> a = ai && Num.eq_num k k') cs) coeffs)
    mods;;

let contains sub s =
  let n = String.length sub and m = String.length s in
  let rec go j =
    if j + n > m then false
    else if String.sub s j n = sub then true
    else go (j + 1) in
  n = 0 || go 0;;

let rel_sig rels =
  String.concat ";"
    (List.map (fun (cs, r, prov, kind, int_ok) ->
         Printf.sprintf "%s|%s|%s|%b|%s"
           (String.concat "," (List.map (fun (ai,k) ->
                Printf.sprintf "%d:%s" ai (Num.string_of_num k)) cs))
           (Num.string_of_num r) kind int_ok
           (String.concat "," (List.map (fun (ri,w) ->
                Printf.sprintf "%d:%s" ri (Num.string_of_num w)) prov)))
       rels);;

let proj_sig proj =
  let (okp, inc, cap, core, pr, rb, mb, ib) = proj in
  let (m, rank, nullity, nrel) = core in
  let (prank, pnull, pcodim) = pr in
  let (prels, brels, beq, bsum, bother) = rb in
  let (mrels, mcount, minf, moduli, wn, wspread, ratonly) = mb in
  let (rawrc, relrank, relmod, prrelrank, restr, pra, pred) = ib in
  let mods_s = String.concat ","
      (List.map (fun (cs,r,d,wn,sp) ->
           Printf.sprintf "%s|%s|%s|%d|%d"
             (String.concat "," (List.map (fun (ai,k) ->
                  Printf.sprintf "%d:%s" ai (Num.string_of_num k)) cs))
             (Num.string_of_num r) (Num.string_of_num d) wn sp) mrels) in
  Printf.sprintf
    "ok=%b inc=%b cap=%s m=%d rank=%d null=%d nrel=%d pr=%d pn=%d pc=%d raw=%d rc=%d rm=%d rr=%d restr=%d pra=%d pred=%d beq=%d bsum=%d both=%d mcount=%d minf=%d moduli=[%s] wn=%d ws=%d rat=%d prels=%s brels=%s mrels=%s"
    okp inc cap m rank nullity nrel prank pnull pcodim rawrc relrank
    relmod prrelrank restr pra pred beq bsum bother mcount minf
    (String.concat "," (List.map Num.string_of_num moduli))
    wn wspread ratonly (rel_sig prels) (rel_sig brels) mods_s;;

(* ------------------------------------------------------------------------- *)
(* (a) Larger system with irrelevant free directions: projected rank less    *)
(* than total nullity, exact expected values                                 *)
(* ------------------------------------------------------------------------- *)

let () =
  let atoms = [|x; y; z; w; u; v|] in
  let rows = [| row 0 [(0,1); (1,1); (2,1)];
               row 0 [(3,1); (4,1)] |] in
  let bounds = Array.make 6 (None, None) in
  let vals = Array.make 6 None in
  let proj = ws_affine_projection atoms rows bounds vals
      ~relevant:[0; 3] ~max_pairs:64 ~max_relations:32 in
  let (okp, inc, cap, (m, rank, nullity, nrel), (prank, pnull, pcodim),
       (prels, brels, beq, bsum, bother),
       (mrels, mcount, minf, moduli, wn, wspread, ratonly),
       (rawrc, relrank, relmod, prrelrank, restr, pra, pred)) = proj in
  ignore inc; ignore prels; ignore brels; ignore beq; ignore bsum;
  ignore bother; ignore mrels; ignore mcount; ignore minf; ignore moduli;
  ignore wn; ignore wspread; ignore ratonly; ignore rawrc; ignore relrank;
  ignore relmod; ignore prrelrank; ignore restr; ignore pra; ignore pred;
  ok "project: analysis succeeds with no cap"
    (okp && cap = "");
  ok "project: exact total rank/nullity and relevant count"
    (m = 6 && rank = 2 && nullity = 4 && nrel = 2);
  ok "project: projected rank strictly less than total nullity with exact value"
    (prank = 2 && prank < nullity && pnull = 2 && pcodim = 0);
  ok "project: matrix rank helper exact"
    (ws_proj_dense_rank
       [| [| num 1; num 0 |]; [| num 0; num 1 |]; [| num 1; num 1 |] |] 2 = 2 &&
     ws_proj_dense_rank
       [| [| num 1; num 0 |]; [| num 2; num 0 |] |] 2 = 1)
;;

(* ------------------------------------------------------------------------- *)
(* (b) Projected invariants on relevant atoms and rank modulo existing rows  *)
(* ------------------------------------------------------------------------- *)

let () =
  let atoms = [|x; y; z; w; u|] in
  let rows = [| row (-2) [(0,1); (1,1)];
               row (-5) [(2,1); (3,1); (4,1)] |] in
  let bounds = Array.make 5 (None, None) in
  let vals = Array.make 5 None in
  let proj = ws_affine_projection atoms rows bounds vals
      ~relevant:[0; 1] ~max_pairs:64 ~max_relations:32 in
  let (okp, _, cap, (m, rank, nullity, nrel), (prank, pnull, pcodim),
       (prels, _, _, _, _), (_, _, _, _, _, _, _),
       (rawrc, relrank, relmod, prrelrank, restr, pra, pred)) = proj in
  ok "invariant: analysis ok"
    (okp && cap = "" && m = 5 && rank = 2 && nullity = 3 && nrel = 2);
  ok "invariant: exact projected rank/nullity/invariant dimension"
    (prank = 1 && pnull = 2 && pcodim = 1);
  ok "invariant: projected basis is x+y=2 with exact provenance"
    (List.length prels = 1 &&
     relation_exists prels [(0, num 1); (1, num 1)] (num 2)
       (fun _ -> true) &&
     (let (_, _, prov, _, _) = List.hd prels in
      List.exists (fun (ri, _) -> ri = 0) prov) &&
     List.for_all (fun (cs, r, _, _, iok) ->
         iok && Num.eq_num r (num 2) &&
         List.length cs = 2 &&
         List.exists (fun (a,k) -> a = 0 && Num.eq_num k (num 1)) cs &&
         List.exists (fun (a,k) -> a = 1 && Num.eq_num k (num 1)) cs)
       prels);
  ok "invariant: relation rank modulo existing row space is honest (zero)"
    (rawrc = 1 && relrank = 1 && relmod = 0 &&
     prrelrank = 1 && restr = 1);
  ok "invariant: adding consequences does not reduce projected freedom"
    (pra = 1 && pred = 0)
;;

(* ------------------------------------------------------------------------- *)
(* (c) Binary conditional dependencies and irrelevant-only relation honesty  *)
(* ------------------------------------------------------------------------- *)

let () =
  let atoms = [|x; y; z; w; u; v|] in
  let rows = [| row 0 [(0,1); (1,-1)];
               row (-1) [(2,1); (3,1)];
               row 0 [(4,1); (5,-1)] |] in
  let bounds = Array.make 6 (None, None) in
  for i = 0 to 3 do
    bounds.(i) <- (Some(num 0), Some(num 1))
  done;
  let vals = Array.make 6 None in
  let proj = ws_affine_projection atoms rows bounds vals
      ~relevant:[0; 1; 2; 3] ~max_pairs:128 ~max_relations:32 in
  let (okp, _, cap, (m, rank, nullity, nrel), (prank, pnull, pcodim),
       (prels, brels, beq, bsum, bother),
       (_, _, _, _, _, _, _),
       (rawrc, relrank, relmod, prrelrank, restr, pra, pred)) = proj in
  ok "binary: analysis ok with exact projected geometry"
    (okp && cap = "" && m = 6 && rank = 3 && nullity = 3 && nrel = 4 &&
     prank = 2 && pnull = 1 && pcodim = 2);
  ok "binary: projected invariant basis recovers equality and complement"
    (relation_exists prels [(0, num 1); (1, num (-1))] (num 0) (fun _ -> true) &&
     relation_exists prels [(2, num 1); (3, num 1)] (num 1) (fun _ -> true));
  ok "binary: pair dependency counts distinguish equality and complement"
    (beq = 1 && bsum = 1 && bother = 0 &&
     List.length brels = 2);
  ok "binary: honest independence metrics"
    (rawrc = 2 && relrank = 2 && relmod = 0 &&
     prrelrank = 2 && restr = 2 && pcodim = 2 && pra = 2 && pred = 0);
  ok "binary: projection relations supported only on relevant atoms"
    (List.for_all (fun (cs, _, _, _, _) ->
         List.for_all (fun (ai, _) -> ai >= 0 && ai < 4) cs)
       (prels @ brels));
  (* Full relation recovery still discovers the irrelevant-atom-only relation,
     but the projected analysis must not count it as restricting freedom. *)
  let full_stats = ws_affine_relations atoms rows bounds vals
      ~max_pairs:128 ~max_relations:32 ~relevant:[0;1;2;3] in
  let (_, _, _, _, _, _, _, _, _, _, _, full_rels) = full_stats in
  ok "binary: irrelevant-only relation exists in full system but not projected"
    (relation_exists full_rels [(4, num 1); (5, num (-1))] (num 0)
       (fun _ -> true) &&
     not (List.exists (fun (cs, _, _, _, _) ->
         List.exists (fun (ai, _) -> ai = 4 || ai = 5) cs)
       (prels @ brels)) &&
     restr = 2 && pcodim = 2)
;;

(* ------------------------------------------------------------------------- *)
(* (d) Modular/integrality restrictions and rational-only distinction        *)
(* ------------------------------------------------------------------------- *)

let () =
  let atoms = [|x; y|] in
  let rows = [| row (-7) [(0,2); (1,1)] |] in
  let bounds = Array.make 2 (None, None) in
  let vals = Array.make 2 None in
  let proj = ws_affine_projection atoms rows bounds vals
      ~relevant:[1] ~max_pairs:32 ~max_relations:16 in
  let (okp, _, cap, (m, rank, nullity, nrel), (prank, pnull, pcodim),
       (prels, _, _, _, _),
       (mrels, mcount, minf, moduli, wn, wspread, ratonly),
       (_, _, _, _, _, _, _)) = proj in
  ignore pnull;
  ok "modular: rational projection has no invariant on y"
    (okp && cap = "" && m = 2 && rank = 1 && nullity = 1 && nrel = 1 &&
     prank = 1 && pcodim = 0 && prels = []);
  ok "modular: gcd restriction y = 1 (mod 2) derived from 2x+y=7"
    (mcount = 1 && minf = 0 && ratonly = 0 &&
     moduli = [num 2] &&
     mod_exists mrels [(1, num 1)] (num 1) (num 2));
  ok "modular: deterministic integer witness confirms invariant spread"
    (wn >= 1 && wspread = 0 &&
     List.for_all (fun (_, _, _, _, sp) -> sp = 0) mrels);
  (* combination of rows produces a modular restriction: y+z = 0 (mod 2) *)
  let atoms3 = [|x; y; z|] in
  let rows3 = [| row (-1) [(0,1); (1,1)];
                 row (-1) [(0,1); (2,1)] |] in
  let b3 = Array.make 3 (None, None) in
  let v3 = Array.make 3 None in
  let proj3 = ws_affine_projection atoms3 rows3 b3 v3
      ~relevant:[1; 2] ~max_pairs:32 ~max_relations:16 in
  let (_, _, _, _, _, _, (mrels3, mcount3, _, moduli3, _, _, _), _) = proj3 in
  ok "modular: row-combination gcd restriction y+z = 0 (mod 2)"
    (mcount3 >= 1 && List.exists (Num.eq_num (num 2)) moduli3 &&
     mod_exists mrels3 [(1, num 1); (2, num 1)] (num 0) (num 2));
  (* rational-only consequence 2x = 1 is not presented as an integer identity *)
  let atoms1 = [|x|] in
  let b1 = Array.make 1 (None, None) in
  let v1 = Array.make 1 None in
  let proj_rat = ws_affine_projection atoms1 [| row (-1) [(0,2)] |] b1 v1
      ~relevant:[0] ~max_pairs:16 ~max_relations:16 in
  let (okr, _, _, (_, _, _, _), (_, _, pcodim_r),
       (prels_r, _, _, _, _),
       (mrels_r, mcount_r, _, _, _, _, ratonly_r),
       _) = proj_rat in
  ok "rational-only: non-integer consequence recorded and not installed"
    (okr && pcodim_r = 1 && ratonly_r >= 1 && mcount_r = 0 &&
     mrels_r = [] &&
     List.exists (fun (cs, r, _, _, iok) ->
         iok = false && List.length cs = 1 &&
         fst (List.hd cs) = 0 &&
         Num.eq_num r (Num.div_num (num 1) (num 2))) prels_r &&
     not (List.exists (fun (_, _, _, _, iok) -> iok) prels_r));
  let proj_int = ws_affine_projection atoms1 [| row (-2) [(0,2)] |] b1 v1
      ~relevant:[0] ~max_pairs:16 ~max_relations:16 in
  let (_, _, _, _, _, (prels_i, _, _, _, _), _, _) = proj_int in
  ok "rational-only: integral identity 2x=2 yields x=1 with int_ok"
    (relation_exists prels_i [(0, num 1)] (num 1) (fun _ -> true))
;;

(* ------------------------------------------------------------------------- *)
(* (e) Determinism and caps (fail closed, no exception escape)               *)
(* ------------------------------------------------------------------------- *)

let () =
  let big_n = 300 in
  let atoms_big = Array.make big_n x in
  let vals_big = Array.make big_n None in
  let bounds_big = Array.make big_n (None, None) in
  let proj_big = ws_affine_projection atoms_big [||] bounds_big vals_big
      ~relevant:[0] ~max_pairs:16 ~max_relations:16 in
  let (okp_big, _, cap_big, _, _, _, _, _) = proj_big in
  ok "caps: oversized unresolved system fails closed with cap tag"
    (not okp_big && contains "WS_PROJ_CAP" cap_big);
  let rows_many =
    Array.of_list (List.init 600 (fun _ -> row 0 [(0,1)])) in
  let proj_rows = ws_affine_projection [|x|] rows_many
      [| (None, None) |] [| None |]
      ~relevant:[0] ~max_pairs:16 ~max_relations:16 in
  let (okp_rows, _, cap_rows, _, _, _, _, _) = proj_rows in
  ok "caps: oversized row array fails closed with cap tag"
    (not okp_rows && contains "WS_PROJ_CAP" cap_rows);
  (* determinism: repeat the binary case and compare full signatures *)
  let atoms = [|x; y; z; w; u; v|] in
  let rows = [| row 0 [(0,1); (1,-1)];
               row (-1) [(2,1); (3,1)];
               row 0 [(4,1); (5,-1)] |] in
  let bounds = Array.make 6 (None, None) in
  for i = 0 to 3 do bounds.(i) <- (Some(num 0), Some(num 1)) done;
  let vals = Array.make 6 None in
  let p1 = ws_affine_projection atoms rows bounds vals
      ~relevant:[0; 1; 2; 3] ~max_pairs:128 ~max_relations:32 in
  let p2 = ws_affine_projection atoms rows bounds vals
      ~relevant:[0; 1; 2; 3] ~max_pairs:128 ~max_relations:32 in
  ok "determinism: repeated projection identical"
    (proj_sig p1 = proj_sig p2);
  (* cap on pair search is respected without exception *)
  let p3 = ws_affine_projection atoms rows bounds vals
      ~relevant:[0; 1; 2; 3] ~max_pairs:0 ~max_relations:32 in
  let (okp3, _, cap3, _, _, (_, _, beq3, bsum3, _), _, _) = p3 in
  ok "caps: zero pair cap disables pair search deterministically"
    (okp3 && cap3 = "" && beq3 = 0 && bsum3 = 0)
;;

(* ------------------------------------------------------------------------- *)
(* (f) Forward-Montgomery integration with real kernel certification          *)
(* ------------------------------------------------------------------------- *)

let () =
  let h0 = ASSUME (eqi (mkadd (mkadd x y) z) (lit (num 3))) in
  let h1 = ASSUME (eqi (mksub (mkadd x y) z) (lit (num 1))) in
  let f0 = form_of_thm h0 and f1 = form_of_thm h1 in
  let (rels, stats, provs, failed) =
    fwd_wc_affine_relation_rows [(h0, f0); (h1, f1)] [] [x; y; z]
      ~relevant_atoms:[x; y; z] () in
  fwd_wc_measure_print "selftest" stats;
  let allowed = [concl h0; concl h1] in
  let hyp_ok th =
    stamp_ok th && List.for_all (fun h ->
        List.exists (aconv h) allowed) (hyp th) in
  ok "integration: projected relations certified without failures"
    (failed = [] && rels <> []);
  ok "integration: certified theorems kernel-checked with source hyps"
    (List.for_all (fun (th, _) -> hyp_ok th) rels);
  ok "integration: exact conclusions x+y=2 and z=1"
    (List.exists (fun (_, f) ->
         form_is f ([(x, num 1); (y, num 1)], num (-2))) rels &&
     List.exists (fun (_, f) ->
         form_is f ([(z, num 1)], num (-1))) rels);
  ok "integration: provenance names source rows and weights"
    (provs <> [] &&
     List.for_all (fun s -> contains "rows=[" s) provs &&
     List.exists (fun s -> contains "0:" s && contains "1:" s) provs);
  (* projected measurement wrapper agrees with the shared geometry *)
  let (proj_opt, proj_caps) =
    fwd_wc_affine_projection_rows [(h0, f0); (h1, f1)] [] [x; y; z]
      ~relevant_atoms:[x; y; z] () in
  (match proj_opt with
   | Some proj ->
       fwd_wc_projection_print "selftest" proj;
       let (okp, _, cap, (m, rank, nullity, nrel),
            (prank, pnull, pcodim),
            (prels, _, _, _, _),
            (_, _, _, _, _, _, _),
            (rawrc, relrank, relmod, prrelrank, restr, pra, pred)) = proj in
       ok "integration: projection wrapper exact geometry and invariants"
         (okp && cap = "" && proj_caps = [] && m = 3 && rank = 2 &&
          nullity = 1 && nrel = 3 && prank = 1 && pnull = 0 && pcodim = 2 &&
          List.length prels = 2 && rawrc = 2 && relrank = 2 &&
          relmod = 0 && prrelrank = 2 && restr = 2 && pra = 1 && pred = 0)
   | None ->
       ok "integration: projection wrapper exact geometry and invariants" false);
  (* repeated call deterministic *)
  let (rels2, _, provs2, failed2) =
    fwd_wc_affine_relation_rows [(h0, f0); (h1, f1)] [] [x; y; z]
      ~relevant_atoms:[x; y; z] () in
  ok "integration: repeated relation recovery deterministic"
    (failed2 = [] && provs2 = provs &&
     List.length rels2 = List.length rels &&
     List.for_all2 (fun (t1, _) (t2, _) -> aconv (concl t1) (concl t2))
       rels rels2);
  (* fixed-atom substitution exercises fwd_prove_imps in the kernel *)
  let lth = ASSUME (le (lit (num 5)) kfix) in
  let hth = ASSUME (le kfix (lit (num 5))) in
  let hrow = ASSUME (eqi (mkadd kfix x) (lit (num 8))) in
  let tbl = [(kfix, (Some(num 5, lth), Some(num 5, hth)))] in
  let (frels, fstats, fprovs, ffailed) =
    fwd_wc_affine_relation_rows [(hrow, form_of_thm hrow)] tbl [kfix; x]
      ~relevant_atoms:[kfix; x] () in
  ignore fstats;
  let fallowed = [concl hrow; concl lth; concl hth] in
  ok "integration: fixed-atom substitution certifies x=3 via kernel"
    (ffailed = [] &&
     List.exists (fun (th, f) ->
         form_is f ([(x, num 1)], num (-3)) &&
         stamp_ok th &&
         List.for_all (fun h -> List.exists (aconv h) fallowed) (hyp th))
       frels);
  ok "integration: fixed provenance names source and fixed rows"
    (fprovs <> [] && List.exists (fun s ->
         contains "rows=[" s && contains "fixed=[" s) fprovs);
  (* proportional-form deduplication: relation already present as a row *)
  let heq = ASSUME (eqi (mkadd x y) (lit (num 2))) in
  let (drels, dstats, dprovs, dfailed) =
    fwd_wc_affine_relation_rows [(heq, form_of_thm heq)] [] [x; y]
      ~relevant_atoms:[x; y] () in
  ignore dstats; ignore dprovs;
  ok "integration: relation already present is deduplicated"
    (dfailed = [] && drels = []);
  ok "unchanged: split limit remains 4" (fwd_split_limit = 4)
;;

Printf.printf "T11_152_2_GOAL_PROJECTED_KERNEL checks=%d failures=%d\n%!"
  !checks !failures;;
