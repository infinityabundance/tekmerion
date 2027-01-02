(* Driver for tests/t11_152_1_bound_aware_completion_selftest.sh.
 *
 * The shell script prepends tests/bridge_fwd_cert_shim.ml, the blocks
 * between BEGIN/END FWD_CERT_STANDALONE and BEGIN/END FWD_WORD_STANDALONE
 * in tools/bridge_fwd_mont.ml (the latter contains the verbatim shared
 * WS_SAMPLER_STANDALONE block and its production hook assignment), and the
 * cached completion mirror fwd_wc_rref_build_entry /
 * fwd_wc_rref_complete_pair.  Every assertion therefore runs inside the real
 * HOL Light kernel with the production exact Phase-I simplex
 * fwd_cert_lp_feasible_fast bound to ws_feasible_hook.
 *
 * Checks:
 *   (a) coupled bounds where independent free-variable choice fails but a
 *       joint feasible integer completion exists, including a non-trivial
 *       rational-feasibility case with several free variables;
 *   (b) genuinely infeasible coupled bounds are reported honestly as
 *       infeasible bounds;
 *   (c) integrality/divisibility: rational-fractional but integer-feasible
 *       system repaired through the congruence lattice, and an integer-
 *       infeasible congruence system rejected honestly;
 *   (d) rational=true accepts a rational coupled completion where
 *       rational=false rejects with reject_nonint;
 *   (e) inconsistent / contradictory-row systems fail closed;
 *   (f) fwd_wc_rref_complete_pair agrees exactly with ws_rref_complete
 *       (values and ws_rref_reason) across the suite, including cache reuse
 *       and the bounded cache-size invariant;
 *   (g) determinism across repeated calls with the same seed;
 *   plus explicit hook contract checks (feasible and proven-infeasible),
 *   resource-cap honesty (a capped instance is not reported as infeasible
 *   bounds), real kernel checks of completed equations, and the T11.152.3
 *   evidence-gated classification contract: empty evidence yields the honest
 *   `ws_class_integer' abstraction, while supplied validated premise and
 *   semantic terms yield `ws_class_concrete' for the same assignments.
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
let mkadd a b = mk_binop add_tm a b;;
let mkmul a b = mk_binop mul_tm a b;;

let x = mk_var("tx", `:int`);;
let y = mk_var("ty", `:int`);;
let z = mk_var("tz", `:int`);;
let w = mk_var("tw", `:int`);;

let row c terms =
  (num c, List.map (fun (i,k) -> (i, num k)) terms);;
let all_some a = Array.for_all (fun v -> v <> None) a;;
let getv a i = match a.(i) with Some v -> v | None -> failwith "getv";;
let row_sum_zero rows va =
  Array.for_all (fun (c0, terms) ->
      List.fold_left (fun acc (i,k) ->
          Num.add_num acc (Num.mult_num k (getv va i))) c0 terms
      |> (fun s -> Num.eq_num s (num 0))) rows;;
let in_bounds bounds va =
  let n = Array.length va in
  let ok = ref true in
  for i = 0 to n - 1 do
    let v = getv va i in
    let (lo,hi) = bounds.(i) in
    if (match lo with Some l -> Num.lt_num v l | None -> false) ||
       (match hi with Some h -> Num.gt_num v h | None -> false)
    then ok := false
  done;
  !ok;;
let all_int_vals va =
  Array.for_all (fun ov ->
      match ov with Some v -> Num.is_integer_num v | None -> false) va;;

let opt_num_eq a b =
  match a, b with
  | None, None -> true
  | Some u, Some v -> Num.eq_num u v
  | _ -> false;;
let opt_vals_eq a b =
  match a, b with
  | None, None -> true
  | Some va, Some vb ->
      Array.length va = Array.length vb &&
      (let good = ref true in
       for i = 0 to Array.length va - 1 do
         if not (opt_num_eq va.(i) vb.(i)) then good := false
       done;
       !good)
  | _ -> false;;

(* Concrete kernel check of a row equation on completed values. *)
let row_term c0 terms va =
  let parts = ref [] in
  if not (Num.eq_num c0 (num 0)) then parts := lit c0 :: !parts;
  List.iter (fun (i,k) ->
      let v = getv va i in
      let t =
        if Num.eq_num k (num 1) then lit v
        else mkmul (lit k) (lit v) in
      parts := t :: !parts) terms;
  match !parts with
  | [] -> lit (num 0)
  | t :: ts -> List.fold_left (fun a b -> mkadd a b) t ts;;
let kernel_rows_ok rows va =
  Array.for_all (fun (c0, terms) ->
      let tm = eqi (row_term c0 terms va) (lit (num 0)) in
      let th = prove(tm, CONV_TAC INT_REDUCE_CONV) in
      stamp_ok th) rows;;

let classify atoms rows bounds va =
  ws_classify_assignment atoms va ~row_contrib:rows ~eff_bounds:bounds
    ~premise_terms:[] ~semantic_terms:[];;
let classify_ev atoms rows bounds va premise semantic =
  ws_classify_assignment atoms va ~row_contrib:rows ~eff_bounds:bounds
    ~premise_terms:premise ~semantic_terms:semantic;;

(* Compare the cached pair against the shared function for the production
   retry sequence (default heuristic then zero-free retry), and verify cache
   reuse on a repeated call with the same input and cache. *)
let check_pair label atoms rows bounds vals ~rational ~seed =
  let cache = Hashtbl.create 8 in
  let r_def = ws_rref_complete atoms rows bounds vals ~rational ~seed in
  let reason_def = !ws_rref_reason in
  let r_zero =
    ws_rref_complete ~zero_free:true atoms rows bounds vals ~rational ~seed in
  let reason_zero = !ws_rref_reason in
  let (pf, ps) =
    fwd_wc_rref_complete_pair cache atoms rows bounds vals ~rational ~seed in
  let pair_reason = !ws_rref_reason in
  let (pf2, ps2) =
    fwd_wc_rref_complete_pair cache atoms rows bounds vals ~rational ~seed in
  let pair_reason2 = !ws_rref_reason in
  let expected_second = if r_def = None then r_zero else None in
  let expected_reason =
    match r_def with
    | Some _ -> reason_def
    | None -> reason_zero in
  ok ("pair " ^ label ^ ": first values agree")
    (opt_vals_eq r_def pf);
  ok ("pair " ^ label ^ ": second values agree")
    (opt_vals_eq expected_second ps);
  ok ("pair " ^ label ^ ": reason agrees")
    (pair_reason = expected_reason);
  ok ("pair " ^ label ^ ": cache reuse identical")
    (opt_vals_eq pf pf2 && opt_vals_eq ps ps2 &&
     pair_reason = pair_reason2);;

(* ------------------------------------------------------------------------- *)
(* Hook contract: the selftest session binds the extracted production exact  *)
(* simplex; a nonzero-RHS feasible instance cannot be accepted by the       *)
(* zero-point fallback, and an empty polyhedron returns tag 0 (not tag 2).   *)
(* ------------------------------------------------------------------------- *)

let () =
  let m1 = [| [| num 1; num 1 |] |] and r1 = [| num 2 |] in
  let (tag, sol) = !ws_feasible_hook m1 r1 2 in
  ok "hook: bound to production exact simplex (nonzero feasible)"
    (tag = 1 &&
     (match sol with
      | Some zv ->
          Array.length zv = 2 &&
          Num.eq_num (Num.add_num zv.(0) zv.(1)) (num 2) &&
          Num.le_num (num 0) zv.(0) && Num.le_num (num 0) zv.(1)
      | None -> false));
  let m2 = [| [| num 1; num 1 |]; [| num 1; num 1 |] |]
  and r2 = [| num 1; num 2 |] in
  let (tag2, _) = !ws_feasible_hook m2 r2 2 in
  ok "hook: proven-empty polyhedron distinguished as tag 0"
    (tag2 = 0);
;;

(* ------------------------------------------------------------------------- *)
(* (a) Coupled bounds: independent free choice fails, joint point exists.    *)
(* ------------------------------------------------------------------------- *)

let () =
  let atoms = [|x; y; z|] in
  let rows = [| row 0 [(0,1);(1,-1);(2,-1)] |] in (* x - y - z = 0 *)
  let bounds = [| (Some(num 5), Some(num 5));
                  (Some(num 0), Some(num 10));
                  (Some(num 0), Some(num 10)) |] in
  let vals = [| None; None; None |] in
  let res = ws_rref_complete atoms rows bounds vals ~rational:false ~seed:0 in
  ok "coupled: heuristic failure repaired to joint integer solution"
    (match res with
     | Some vf ->
         all_some vf && all_int_vals vf && in_bounds bounds vf &&
         row_sum_zero rows vf &&
         Num.eq_num (getv vf 0) (num 5) &&
         Num.eq_num (Num.add_num (getv vf 1) (getv vf 2)) (num 5) &&
         !ws_rref_reason = "ok" &&
         kernel_rows_ok rows vf &&
         classify atoms rows bounds vf = Some ws_class_integer &&
         classify_ev atoms rows bounds vf
           [le (lit (num 0)) y] [le (lit (num 1)) x]
           = Some ws_class_concrete
     | None -> false);
  (* Non-trivial rational LP with two coupled pivots and two free variables. *)
  let atoms2 = [|x; y; z; w|] in
  let rows2 = [| row 0 [(0,1);(1,-1);(2,-1)];
                 row 0 [(3,1);(1,-1);(2,1)] |] in
    (* x - y - z = 0,  w - y + z = 0  =>  y = w + z, x = w + 2z *)
  let bounds2 = [| (Some(num 7), Some(num 7));
                   (Some(num 0), Some(num 10));
                   (Some(num 0), Some(num 10));
                   (Some(num 1), Some(num 1)) |] in
  let vals2 = [| None; None; None; None |] in
  let res2 = ws_rref_complete atoms2 rows2 bounds2 vals2
      ~rational:false ~seed:0 in
  ok "coupled: multi-free-variable rational LP repair"
    (match res2 with
     | Some vf ->
         all_some vf && all_int_vals vf && in_bounds bounds2 vf &&
         row_sum_zero rows2 vf &&
         Num.eq_num (getv vf 0) (num 7) &&
         Num.eq_num (getv vf 1) (num 4) &&
         Num.eq_num (getv vf 2) (num 3) &&
         Num.eq_num (getv vf 3) (num 1) &&
         !ws_rref_reason = "ok" &&
         kernel_rows_ok rows2 vf &&
         classify atoms2 rows2 bounds2 vf = Some ws_class_integer &&
         classify_ev atoms2 rows2 bounds2 vf
           [le (lit (num 0)) x] [le (lit (num 1)) x]
           = Some ws_class_concrete
     | None -> false);
;;

(* ------------------------------------------------------------------------- *)
(* (b) Genuinely infeasible coupled bounds: honest reject_bounds.            *)
(* ------------------------------------------------------------------------- *)

let () =
  let atoms = [|x; y; z|] in
  let rows = [| row 0 [(0,1);(1,-1);(2,-1)] |] in
  let bounds = [| (Some(num 5), Some(num 6));
                  (Some(num 0), Some(num 2));
                  (Some(num 0), Some(num 2)) |] in
  let vals = [| None; None; None |] in
  let res = ws_rref_complete atoms rows bounds vals ~rational:false ~seed:0 in
  ok "infeasible: coupled empty polyhedron rejected"
    (res = None);
  ok "infeasible: reported honestly as infeasible bounds"
    (!ws_rref_reason = "reject_bounds");
;;

(* ------------------------------------------------------------------------- *)
(* (c) Integrality / divisibility inside a rational-feasible polyhedron.     *)
(* ------------------------------------------------------------------------- *)

let () =
  (* 2x + 3y = 1, y in [0,2]; seed 16 makes the heuristic free choice y=0,
     giving x=1/2 and reject_nonint; the integer point requires y=1. *)
  let atoms = [|x; y|] in
  let rows = [| row (-1) [(0,2);(1,3)] |] in
  let bounds = [| (None, None); (Some(num 0), Some(num 2)) |] in
  let vals = [| None; None |] in
  let res = ws_rref_complete atoms rows bounds vals ~rational:false ~seed:16 in
  ok "divisibility: fractional rational point repaired by congruence lattice"
    (match res with
     | Some vf ->
         all_some vf && all_int_vals vf && in_bounds bounds vf &&
         row_sum_zero rows vf &&
         Num.eq_num (getv vf 0) (num (-1)) &&
         Num.eq_num (getv vf 1) (num 1) &&
         !ws_rref_reason = "ok" &&
         kernel_rows_ok rows vf &&
         classify atoms rows bounds vf = Some ws_class_integer &&
         classify_ev atoms rows bounds vf
           [le (lit (num 0)) y] [le (lit (num 1)) y]
           = Some ws_class_concrete
     | None -> false);
  (* 2x + 2y = 1 has a rational solution (x+y=1/2) but no integer point:
     the gcd/divisibility test proves integral infeasibility. *)
  let atoms2 = [|x; y|] in
  let rows2 = [| row (-1) [(0,2);(1,2)] |] in
  let bounds2 = [| (None, None); (Some(num 0), Some(num 2)) |] in
  let res2 = ws_rref_complete atoms2 rows2 bounds2 vals
      ~rational:false ~seed:0 in
  ok "divisibility: gcd-infeasible integer system rejected"
    (res2 = None);
  ok "divisibility: honest reject_nonint reason"
    (!ws_rref_reason = "reject_nonint");
;;

(* ------------------------------------------------------------------------- *)
(* (d) rational=true accepts where rational=false rejects.                   *)
(* ------------------------------------------------------------------------- *)

let () =
  (* 2x + 3y = 1, y in [0,2] rational sample always accepted:
     the heuristic value itself is rational and in bounds. *)
  let atoms = [|x; y|] in
  let rows = [| row (-1) [(0,2);(1,3)] |] in
  let bounds = [| (None, None); (Some(num 0), Some(num 2)) |] in
  let vals = [| None; None |] in
  let rr = ws_rref_complete atoms rows bounds vals ~rational:true ~seed:16 in
  ok "rational: rational completion produced"
    (match rr with
     | Some vf -> all_some vf && in_bounds bounds vf && row_sum_zero rows vf &&
                  Num.eq_num (getv vf 0) (Num.div_num (num 1) (num 2)) &&
                  Num.eq_num (getv vf 1) (num 0) &&
                  !ws_rref_reason = "ok" &&
                  classify atoms rows bounds vf = Some ws_class_rational
     | None -> false);
  (* Coupled rational system: x = w + 2z, y = w + z, w = 1, x = 4 forces
     z = 3/2 and y = 5/2.  The heuristic fails bounds (x = 5) so the
     bound-aware rational LP repairs; rational=false must reject. *)
  let atoms2 = [|x; y; z; w|] in
  let rows2 = [| row 0 [(0,1);(1,-1);(2,-1)];
                 row 0 [(3,1);(1,-1);(2,1)] |] in
  let bounds2 = [| (Some(num 4), Some(num 4));
                   (Some(num 0), Some(num 10));
                   (Some(num 0), Some(num 10));
                   (Some(num 1), Some(num 1)) |] in
  let vals2 = [| None; None; None; None |] in
  let rr2 = ws_rref_complete atoms2 rows2 bounds2 vals2
      ~rational:true ~seed:0 in
  ok "rational: coupled fractional repair accepted"
    (match rr2 with
     | Some vf ->
         all_some vf && in_bounds bounds2 vf && row_sum_zero rows2 vf &&
         Num.eq_num (getv vf 0) (num 4) &&
         Num.eq_num (getv vf 1) (Num.div_num (num 5) (num 2)) &&
         Num.eq_num (getv vf 2) (Num.div_num (num 3) (num 2)) &&
         Num.eq_num (getv vf 3) (num 1) &&
         !ws_rref_reason = "ok" &&
         classify atoms2 rows2 bounds2 vf = Some ws_class_rational
     | None -> false);
  let ri = ws_rref_complete atoms2 rows2 bounds2 vals2
      ~rational:false ~seed:0 in
  ok "rational: same coupled system rejected under rational=false"
    (ri = None);
  ok "rational: rejection reason is reject_nonint"
    (!ws_rref_reason = "reject_nonint");
;;

(* ------------------------------------------------------------------------- *)
(* (e) Inconsistent / contradictory-row systems fail closed.                 *)
(* ------------------------------------------------------------------------- *)

let () =
  let atoms = [|x; y; z|] in
  let bounds = [| (None, None); (None, None); (None, None) |] in
  (* Fixed values make a row zero in unresolved variables with nonzero RHS. *)
  let vals_fixed = [| Some(num 1); Some(num 2); None |] in
  let rows_inc = [| row (-4) [(0,1);(1,1)] |] in
  let r1 = ws_rref_complete atoms rows_inc bounds vals_fixed
      ~rational:false ~seed:0 in
  ok "inconsistent: contradiction from fixed values fails closed"
    (r1 = None && !ws_rref_reason = "inconsistent");
  (* Two active rows with the same unresolved coefficients and different RHS
     reduce to a zero row with nonzero right-hand side. *)
  let rows_bad = [| row 0 [(0,1);(1,1)];
                    row (-1) [(0,1);(1,1)] |] in
  let vals = [| None; None; None |] in
  let r2 = ws_rref_complete atoms rows_bad bounds vals ~rational:false ~seed:0 in
  ok "inconsistent: contradictory rows fail as rowbad"
    (r2 = None && !ws_rref_reason = "rowbad");
;;

(* ------------------------------------------------------------------------- *)
(* Resource-cap honesty: an oversized unresolved system is capped, not       *)
(* confused with an empty polyhedron.                                        *)
(* ------------------------------------------------------------------------- *)

let () =
  let n = 100 in
  let atoms = Array.init n (fun i -> mk_var("qv" ^ string_of_int i, `:int`)) in
  let bounds = Array.make n (Some(num 1), Some(num 1)) in
  let vals = Array.make n None in
  let terms = List.init n (fun i -> (i, 1)) in
  let rows = [| row 0 terms |] in
  let res = ws_rref_complete atoms rows bounds vals ~rational:false ~seed:0 in
  ok "cap: oversized unresolved system returns None"
    (res = None);
  ok "cap: capped result reported honestly as reject_lp_cap"
    (!ws_rref_reason = "reject_lp_cap");
;;

(* ------------------------------------------------------------------------- *)
(* (f)/(g) Cached pair agreement, cache reuse, cache bound, determinism.     *)
(* ------------------------------------------------------------------------- *)

let () =
  let atoms = [|x; y; z|] in
  let bounds = [| (Some(num 5), Some(num 5));
                  (Some(num 0), Some(num 10));
                  (Some(num 0), Some(num 10)) |] in
  let vals = [| None; None; None |] in
  let rows = [| row 0 [(0,1);(1,-1);(2,-1)] |] in
  check_pair "heuristic-accepted-free"
    [|x; y|]
    [| row (-1) [(0,1);(1,1)] |]
    [| (Some(num 0), Some(num 1)); (Some(num 0), Some(num 1)) |]
    [| None; None |] ~rational:false ~seed:0;
  check_pair "coupled-repair" atoms rows bounds vals
    ~rational:false ~seed:0;
  check_pair "infeasible-bounds" atoms rows
    [| (Some(num 5), Some(num 6));
       (Some(num 0), Some(num 2));
       (Some(num 0), Some(num 2)) |]
    vals ~rational:false ~seed:0;
  check_pair "integer-repair" [|x; y|]
    [| row (-1) [(0,2);(1,3)] |]
    [| (None, None); (Some(num 0), Some(num 2)) |]
    [| None; None |] ~rational:false ~seed:16;
  check_pair "integer-infeasible" [|x; y|]
    [| row (-1) [(0,2);(1,2)] |]
    [| (None, None); (Some(num 0), Some(num 2)) |]
    [| None; None |] ~rational:false ~seed:0;
  check_pair "rational-coupled" [|x; y; z; w|]
    [| row 0 [(0,1);(1,-1);(2,-1)];
       row 0 [(3,1);(1,-1);(2,1)] |]
    [| (Some(num 4), Some(num 4));
       (Some(num 0), Some(num 10));
       (Some(num 0), Some(num 10));
       (Some(num 1), Some(num 1)) |]
    [| None; None; None; None |] ~rational:true ~seed:0;
  check_pair "inconsistent-fixed" [|x; y; z|]
    [| row (-4) [(0,1);(1,1)] |]
    [| (None, None); (None, None); (None, None) |]
    [| Some(num 1); Some(num 2); None |] ~rational:false ~seed:0;
  check_pair "rowbad" [|x; y; z|]
    [| row 0 [(0,1);(1,1)]; row (-1) [(0,1);(1,1)] |]
    [| (None, None); (None, None); (None, None) |]
    [| None; None; None |] ~rational:false ~seed:0;;

(* Cache reuse across samples with the same unresolved pattern and rows but
   different bounds right-hand sides (the cached replay only changes RHS). *)
let () =
  let cache = Hashtbl.create 8 in
  let atoms = [|x; y; z|] in
  let rows = [| row 0 [(0,1);(1,-1);(2,-1)] |] in
  let vals = [| None; None; None |] in
  let check bounds seed =
    let r_def = ws_rref_complete atoms rows bounds vals
        ~rational:false ~seed in
    let reason_def = !ws_rref_reason in
    let r_zero = ws_rref_complete ~zero_free:true atoms rows bounds vals
        ~rational:false ~seed in
    let reason_zero = !ws_rref_reason in
    let (pf, ps) =
      fwd_wc_rref_complete_pair cache atoms rows bounds vals
        ~rational:false ~seed in
    let pr = !ws_rref_reason in
    let expected_second = if r_def = None then r_zero else None in
    let expected_reason =
      match r_def with Some _ -> reason_def | None -> reason_zero in
    opt_vals_eq r_def pf && opt_vals_eq expected_second ps &&
    pr = expected_reason in
  let b1 = [| (Some(num 5), Some(num 5));
              (Some(num 0), Some(num 10));
              (Some(num 0), Some(num 10)) |] in
  let b2 = [| (Some(num 7), Some(num 7));
              (Some(num 0), Some(num 10));
              (Some(num 0), Some(num 10)) |] in
  let b3 = [| (Some(num 5), Some(num 6));
              (Some(num 0), Some(num 2));
              (Some(num 0), Some(num 2)) |] in
  ok "cache: reused across same-pattern different bounds"
    (check b1 0 && check b2 0 && check b3 0 &&
     Hashtbl.length cache = 1);;

let () =
  (* Determinism of the repaired values and reasons for repeated calls. *)
  let atoms2 = [|x; y; z; w|] in
  let rows2 = [| row 0 [(0,1);(1,-1);(2,-1)];
                 row 0 [(3,1);(1,-1);(2,1)] |] in
  let bounds2 = [| (Some(num 7), Some(num 7));
                   (Some(num 0), Some(num 10));
                   (Some(num 0), Some(num 10));
                   (Some(num 1), Some(num 1)) |] in
  let vals2 = [| None; None; None; None |] in
  let run () =
    let r = ws_rref_complete atoms2 rows2 bounds2 vals2
        ~rational:false ~seed:0 in
    (r, !ws_rref_reason) in
  let (ra, rea) = run () in
  let (rb, reb) = run () in
  let (rc, rec_) = run () in
  ok "determinism: repaired completion identical across repeated calls"
    (opt_vals_eq ra rb && opt_vals_eq ra rc && rea = reb && rea = rec_);
  (* Determinism of the cached pair on a fresh cache each time. *)
  let pair_run () =
    let ca = Hashtbl.create 8 in
    let (a, b) =
      fwd_wc_rref_complete_pair ca atoms2 rows2 bounds2 vals2
        ~rational:false ~seed:0 in
    (a, b, !ws_rref_reason) in
  let (pa1, pb1, pr1) = pair_run () in
  let (pa2, pb2, pr2) = pair_run () in
  ok "determinism: cached pair identical across fresh caches"
    (opt_vals_eq pa1 pa2 && opt_vals_eq pb1 pb2 && pr1 = pr2);
;;

let () =
  (* Cache-size invariant: at most 16 entries even with many patterns. *)
  let cache = Hashtbl.create 8 in
  let big = Array.init 20 (fun i -> mk_var("rv" ^ string_of_int i, `:int`)) in
  let rows = [| row 0 [(0,1)] |] in
  let bounds = Array.make 20 (None, None) in
  for i = 0 to 19 do
    let vals = Array.make 20 None in
    vals.(i) <- Some(num 0);
    ignore (fwd_wc_rref_complete_pair cache big rows bounds vals
              ~rational:false ~seed:0)
  done;
  ok "cache: bounded at no more than 16 entries"
    (Hashtbl.length cache <= 16 && Hashtbl.length cache > 0);
;;

Printf.printf "T11_152_1_BOUND_KERNEL checks=%d failures=%d\n%!"
  !checks !failures;;
