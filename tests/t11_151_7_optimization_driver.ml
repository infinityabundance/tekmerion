(* T11.151.7 driver: differential and property checks for the generic
   construction-time optimisations added to tools/bridge_fwd_mont.ml:
   - fwd_lf_add_fast matches bridge_lf_add exactly (order, coefficients,
     cancellation/re-add);
   - fwd_lf_of_term_fast matches bridge_lf_of_term exactly;
   - fwd_lf_sum_scaled matches the sequential fwd_lf_add_fast fold;
   - fwd_cert_parse_concl matches the direct linear-form parsers, including
     cache hits;
   - fwd_narrow_feasible_pins (integer fast path + closed-base seeding)
     agrees with fwd_narrow_feasible_pins_generic and with the reference
     fwd_cert_interval_narrow on integer and rational systems, including
     pin conflicts and fallback cases;
   - fwd_probe_closure_grow repeats identically after the row-hash cache
     hit.
   No target, modulus or routine name is used. *)

let check7 = ref 0;;
let fail7 = ref 0;;
let note7 name ok =
  incr check7;
  if not ok then begin
    incr fail7;
    Printf.printf "FAIL %s\n%!" name
  end;;
let guard7 name f =
  incr check7;
  (try
     if not (f ()) then begin
       incr fail7;
       Printf.printf "FAIL %s\n%!" name
     end
   with e ->
     incr fail7;
     Printf.printf "FAIL %s exception %s\n%!" name (Printexc.to_string e));;

let z7 = Num.num_of_int 0;;
let o7 = Num.num_of_int 1;;
let m7 k = Num.num_of_int k;;

let form_eq7 ((xs, c) : (term * Num.num) list * Num.num)
    ((ys, d) : (term * Num.num) list * Num.num) =
  Num.eq_num c d && List.length xs = List.length ys &&
  List.for_all2 (fun (a, k) (b, l) ->
      aconv a b && Num.eq_num k l) xs ys;;

let opt_form_eq7 x y =
  match x, y with
  | Some f, Some g -> form_eq7 f g
  | None, None -> true
  | _ -> false;;

let vars7 = List.init 13 (fun i -> mk_var("v" ^ string_of_int i, `:int`));;
let v7 i = List.nth vars7 i;;

(* 1. fwd_lf_add_fast == bridge_lf_add on small and large forms. *)
let fr_small1 = ([ (v7 0, o7); (v7 1, m7 2) ], m7 3);;
let fr_small2 = ([ (v7 1, m7 (-5)); (v7 2, o7) ], m7 (-1));;
let fr_big1 =
  (List.init 12 (fun i -> (v7 i, m7 (i + 1))), m7 7);;
let fr_big2 =
  ([ (v7 0, m7 (-1)); (v7 3, m7 5); (v7 11, m7 (-12));
     (v7 12, m7 4); (v7 5, m7 0) ], m7 (-7));;
let fr_cancel =
  (List.init 12 (fun i -> (v7 i, m7 (if i mod 2 = 0 then i + 1 else -(i + 1)))),
   m7 (-2));;
guard7 "lf_add_small" (fun () ->
  form_eq7 (fwd_lf_add_fast fr_small1 fr_small2)
    (bridge_lf_add fr_small1 fr_small2));;
guard7 "lf_add_big" (fun () ->
  form_eq7 (fwd_lf_add_fast fr_big1 fr_big2)
    (bridge_lf_add fr_big1 fr_big2));;
guard7 "lf_add_big_cancel_readd" (fun () ->
  let a = fwd_lf_add_fast fr_big1 fr_cancel in
  let b = bridge_lf_add fr_big1 fr_cancel in
  form_eq7 a b &&
  form_eq7 (fwd_lf_add_fast a fr_small2) (bridge_lf_add b fr_small2));;
guard7 "lf_add_zero_scale" (fun () ->
  let zf = (bridge_lf_scale z7 fr_big1) in
  form_eq7 (fwd_lf_add_fast fr_big1 zf) (bridge_lf_add fr_big1 zf));;

(* 2. fwd_lf_of_term_fast == bridge_lf_of_term. *)
let term_of7 f = bridge_lf_term f;;
let term_mix7 =
  mk_binop `(-):int->int->int`
    (mk_binop `(+):int->int->int` (term_of7 fr_big1)
       (mk_binop `(*):int->int->int` (bridge_int_lit (m7 3)) (term_of7 fr_small2)))
    (mk_binop `(*):int->int->int` (term_of7 fr_small1) (bridge_int_lit (m7 (-2))));;
let term_neg7 = mk_comb(bridge_int_neg_tm, term_mix7);;
List.iter (fun (name, tm) ->
    guard7 ("lf_of_term_" ^ name) (fun () ->
      opt_form_eq7 (fwd_lf_of_term_fast tm) (bridge_lf_of_term tm)))
  [ "small", term_of7 fr_small1;
    "big", term_of7 fr_big1;
    "mix", term_mix7 ];;
guard7 "lf_of_term_mix" (fun () ->
  opt_form_eq7 (fwd_lf_of_term_fast term_mix7) (bridge_lf_of_term term_mix7));;
guard7 "lf_of_term_neg" (fun () ->
  opt_form_eq7 (fwd_lf_of_term_fast term_neg7) (bridge_lf_of_term term_neg7));;

(* 3. fwd_lf_sum_scaled == sequential fwd_lf_add_fast fold. *)
let entries7 = [
  (m7 3, fr_big1); (m7 (-1), fr_big2); (z7, fr_small1);
  (m7 2, fr_cancel); (m7 (-3), fr_small2); (m7 1, fr_big1);
];;
guard7 "lf_sum_scaled" (fun () ->
  let ref7 =
    List.fold_left (fun acc (k, f) ->
        fwd_lf_add_fast acc (bridge_lf_scale k f)) ([], z7) entries7 in
  form_eq7 (fwd_lf_sum_scaled entries7) ref7);;
guard7 "lf_sum_scaled_single" (fun () ->
  let f = fwd_lf_add_fast fr_big1 fr_big2 in
  form_eq7 (fwd_lf_sum_scaled [ (m7 1, f) ]) f);;

(* 4. fwd_cert_parse_concl == direct parsers, including cache hits. *)
let lf7_le = mk_binop `(<=):int->int->bool` (term_of7 fr_small1) (term_of7 fr_small2);;
let lf7_lt = mk_binop `(<):int->int->bool` (term_of7 fr_big1) (term_of7 fr_big2);;
let lf7_eq = mk_eq(term_of7 fr_small1, term_of7 fr_small2);;
let check_parse_once7 tm kind direct =
  match fwd_cert_parse_concl tm with
  | Some (k, f) -> k = kind && opt_form_eq7 (Some f) direct
  | None -> direct = None;;
List.iter (fun (name, tm, kind, direct) ->
    guard7 ("parse_" ^ name) (fun () ->
      check_parse_once7 tm kind direct &&
      check_parse_once7 tm kind direct))
  [ ("le", lf7_le, 0, fwd_cert_lf_le lf7_le);
    ("lt", lf7_lt, 1, fwd_cert_lf_lt lf7_lt);
    ("eq", lf7_eq, 2, fwd_cert_lf_eq lf7_eq) ];;
guard7 "parse_nonlinear_none" (fun () ->
  match fwd_cert_parse_concl
          (mk_eq(mk_var("px",`:int`), mk_var("py",`:int`))) with
  | Some (2, _) -> true
  | _ -> false);;

(* 5. pinned narrowing fast path vs generic vs reference. *)
let nx0 = mk_var("nx0", `:int`)
and nx1 = mk_var("nx1", `:int`);;
let nforms7 = [
  ([ (nx0, o7); (nx1, o7) ], m7 (-5));
  ([ (nx0, m7 2) ], m7 (-4));
];;
let nbounds7 = [
  (nx0, (Some z7, Some (m7 10)));
  (nx1, (Some z7, Some (m7 10)));
];;
let ref_infeasible7 forms bounds assignment =
  match assignment with
  | [] -> false
  | (a, _) :: _ ->
      let bounds' = List.fold_left (fun b (x, v) ->
          fwd_cert_bound_set b x (Some v) (Some v)) bounds assignment in
      snd (fwd_cert_interval_narrow forms bounds' a);;
let assignments7 = [
  [ (nx0, m7 2) ]; [ (nx0, m7 5) ]; [ (nx1, m7 3) ];
  [ (nx1, m7 5) ]; [ (nx0, m7 2); (nx1, m7 3) ];
  [ (nx0, m7 2); (nx1, m7 5) ]; [ (nx0, m7 0) ];
];;
List.iter (fun a ->
    guard7 "narrow_pins_integer_agree" (fun () ->
      let r_fast = fwd_narrow_feasible_pins nforms7 nbounds7 a in
      let r_gen = fwd_narrow_feasible_pins_generic nforms7 nbounds7 a in
      let r_ref = ref_infeasible7 nforms7 nbounds7 a in
      r_fast = r_gen && r_gen = r_ref))
  assignments7;;
(* Rational base bounds force the generic path; wrapper must agree. *)
let q7 = Num.div_num o7 (m7 2);;
let qbounds7 = [
  (nx0, (Some q7, Some (m7 10)));
  (nx1, (Some z7, Some (m7 10)));
];;
List.iter (fun a ->
    guard7 "narrow_pins_rational_agree" (fun () ->
      let r_fast = fwd_narrow_feasible_pins nforms7 qbounds7 a in
      let r_gen = fwd_narrow_feasible_pins_generic nforms7 qbounds7 a in
      let r_ref = ref_infeasible7 nforms7 qbounds7 a in
      r_fast = r_gen && r_gen = r_ref))
  assignments7;;
(* Conflict with an implied bound and a non-integer pin exercise fallback. *)
guard7 "narrow_pins_implied_conflict" (fun () ->
  let forms = [ ([ (nx0, o7) ], m7 (-1)) ] in
  let bounds = [ (nx0, (Some z7, Some (m7 10))) ] in
  let a = [ (nx0, m7 5) ] in
  fwd_narrow_feasible_pins forms bounds a =
  fwd_narrow_feasible_pins_generic forms bounds a);;
guard7 "narrow_pins_rational_pin_fallback" (fun () ->
  let a = [ (nx0, q7) ] in
  fwd_narrow_feasible_pins nforms7 nbounds7 a =
  fwd_narrow_feasible_pins_generic nforms7 nbounds7 a);;

(* 6. probe-closure source/cache invariant is checked in the shell script;
   the growth helper lives outside the extracted FWD_WORD block. *)

Printf.printf "T11_151_7_OPT_OK checks=%d failures=%d\n%!" !check7 !fail7;;
