(* Driver for tests/bridge_fwd_cert_selftest.sh (T11.123.9).
 *
 * The shell script prepends tests/bridge_fwd_cert_shim.ml and the block
 * between BEGIN/END FWD_CERT_STANDALONE in tools/bridge_fwd_mont.ml, so every
 * assertion below runs the shipped guard and bounded explicit linear
 * certificate construction inside the real HOL Light kernel.
 *
 * Checks:
 *   - exact rational Phase-I simplex feasibility (feasible/infeasible/empty);
 *   - the structural guard refuses general INT_ARITH_TAC above the threshold
 *     with the FWD_ARITH_GUARD diagnostic, and still accepts a small closure;
 *   - above the threshold the dispatcher uses the bounded certificate, over
 *     multiple parameterizations (variable counts, large constants, `<=`,
 *     `<`, `=`, denominators, equalities);
 *   - every returned implication theorem has no hypotheses, its conclusion is
 *     exactly the stacked implication, and its axiom stamps stay in the
 *     kernel/definition/axiom range [1;2;3];
 *   - modus ponens on the assumptions yields the goal with hypotheses drawn
 *     only from the assumption terms;
 *   - a valid but unprovable-from-assumptions goal fails closed with
 *     FWD_CERT_NOMATCH (never falls back to general INT_ARITH_TAC), and an
 *     unsupported goal shape is wrapped as FWD_ARITH_GUARD.
 *)

let failures = ref 0;;
let checks = ref 0;;

let check name cond =
  incr checks;
  if cond then Printf.printf "OK %s\n%!" name
  else begin
    Printf.printf "FAIL %s\n%!" name;
    incr failures
  end;;

let le a b = BRIDGE_INT_LE a b;;
let lt a b = mk_binop `(<):int->int->bool` a b;;
let eq a b = mk_eq(a,b);;

let var name = mk_var(name, `:int`);;
let lit k = bridge_int_lit k;;

let starts_with p s =
  let n = String.length p in
  String.length s >= n && String.sub s 0 n = p;;

let contains sub s =
  let n = String.length sub and m = String.length s in
  let rec go j =
    if j + n > m then false
    else if String.sub s j n = sub then true
    else go (j + 1) in
  n = 0 || go 0;;



let expect_failure name pred f =
  let matched = ref false and msg = ref "" in
  (try ignore (f ())
   with Failure s -> msg := s; matched := pred s;
     | _ -> ());
  check name !matched;
  if not !matched then Printf.printf "  message: %s\n%!" !msg;
  !msg;;

(* --- 1. Phase-I simplex feasibility -------------------------------- *)

let i = Num.num_of_int;;
let z_ok arr = Array.for_all (fun v -> Num.le_num (i 0) v) arr;;

let () =
  let z = fwd_cert_lp_feasible
      [| [| i 1; i 1 |] |] [| i 2 |] 2 in
  check "lp: 1*x+1*y=2 feasible"
    (match z with
     | Some a -> Array.length a = 2 && z_ok a &&
                 Num.eq_num (Num.add_num a.(0) a.(1)) (i 2)
     | None -> false);

  let z = fwd_cert_lp_feasible
      [| [| i 2; i 0 |]; [| i 0; i 3 |] |] [| i 1; i 3 |] 2 in
  check "lp: diagonal rational solution"
    (match z with
     | Some a -> z_ok a &&
                 Num.eq_num a.(0) (Num.div_num (i 1) (i 2)) &&
                 Num.eq_num a.(1) (i 1)
     | None -> false);

  check "lp: infeasible negative rhs"
    (fwd_cert_lp_feasible [| [| i 1; i 1 |] |] [| i (-1) |] 2 = None);

  check "lp: empty system feasible zero vector"
    (match fwd_cert_lp_feasible [||] [||] 2 with
     | Some a -> Array.length a = 2 && z_ok a
     | None -> false)
;;

(* --- 2. Structural guard threshold --------------------------------- *)

let () =
  check "guard: limit is 8" (fwd_int_arith_guard_limit = 8);

  let a = var "ga" and b = var "gb" in
  let small = List.init 8 (fun k -> ASSUME (le (var (Printf.sprintf "gs%d" k)) a)) in
  let th_small =
    fwd_guarded_int_arith "small_test"
      (ASSUME (le a b) :: List.tl small) (le a b) in
  check "guard: 8 assumptions allowed"
    (List.length (hyp th_small) = 0 &&
     aconv (concl th_small)
       (bridge_mk_imps (ASSUME (le a b) :: List.tl small) (le a b)));

  let junk9 =
    List.init 9 (fun k -> ASSUME (le (var (Printf.sprintf "gj%d" k)) a)) in
  let msg = expect_failure "guard: 9 assumptions refused"
      (fun s -> starts_with "FWD_ARITH_GUARD" s && contains "limit 8" s)
      (fun () -> fwd_guarded_int_arith "guard_test" junk9 (le a a)) in
  check "guard: diagnostic names label/count/limit"
    (contains "guard_test" msg &&
     contains "9 assumptions" msg &&
     contains "limit 8" msg)
;;

(* --- 3. Certificate path and semantics ----------------------------- *)

let check_cert name ths goal th =
  check (name ^ ": no hypotheses") (hyp th = []);
  check (name ^ ": conclusion is stacked implication")
    (aconv (concl th) (bridge_mk_imps ths goal));
  check (name ^ ": stamps bounded")
    (List.for_all (fun s -> List.mem s [1;2;3]) (stamp_of th));
  let g = List.fold_left (fun acc h -> MP acc h) th ths in
  check (name ^ ": MP reaches goal") (aconv (concl g) goal);
  let assms = List.map concl ths in
  check (name ^ ": MP hypotheses from assumptions")
    (List.for_all (fun h -> List.exists (aconv h) assms) (hyp g));;

let () =
  let a = var "ca" and b = var "cb" and c = var "cc" in
  let junk n tag =
    List.init n (fun k -> ASSUME (le (var (Printf.sprintf "%s%d" tag k)) a)) in

  (* denominator clearing with 9 assumptions *)
  let h_two = ASSUME (le (mk_binop bridge_int_mul_tm (lit (i 2)) a) (lit (i 0))) in
  let ths9 = h_two :: junk 8 "d" in
  let goal9 = le a (lit (i 0)) in
  check_cert "cert: denominator <= (9 hyps)"
    ths9 goal9 (fwd_prove_imps "den_le" ths9 goal9);

  (* 2*x <= 1 and 1 <= 2*x implies 2*x = 1 with 9 assumptions *)
  let two_a = mk_binop bridge_int_mul_tm (lit (i 2)) a in
  let h1 = ASSUME (le two_a (lit (i 1))) in
  let h2 = ASSUME (le (lit (i 1)) two_a) in
  let ths9eq = h1 :: h2 :: junk 7 "e" in
  check_cert "cert: equality via denominator (9 hyps)"
    ths9eq (eq two_a (lit (i 1)))
    (fwd_prove_imps "den_eq" ths9eq (eq two_a (lit (i 1))));

  (* strict goal with 10 assumptions *)
  let h3 = ASSUME (lt a b) and h4 = ASSUME (le b c) in
  let ths10 = h3 :: h4 :: junk 8 "s" in
  check_cert "cert: strict transitive (10 hyps)"
    ths10 (lt a c) (fwd_prove_imps "strict" ths10 (lt a c));

  (* large constants (2^64) with 11 assumptions *)
  let big = Num.power_num (i 2) (i 64) in
  let hb1 = ASSUME (le a (lit big)) and hb2 = ASSUME (le (lit big) a) in
  let ths11 = hb1 :: hb2 :: junk 9 "b" in
  check_cert "cert: large constant equality (11 hyps)"
    ths11 (eq a (lit big))
    (fwd_prove_imps "big_eq" ths11 (eq a (lit big)));

  (* equality hypotheses with 12 assumptions *)
  let h5 = ASSUME (eq a b) and h6 = ASSUME (eq b c) in
  let ths12 = h5 :: h6 :: junk 10 "q" in
  check_cert "cert: equality chain (12 hyps)"
    ths12 (eq a c) (fwd_prove_imps "eq_chain" ths12 (eq a c));

  (* many variables: x0 <= x1 <= ... <= x9 with 20 assumptions *)
  let xs = List.init 11 (fun k -> var (Printf.sprintf "x%d" k)) in
  let chain =
    List.init 10 (fun k -> ASSUME (le (List.nth xs k) (List.nth xs (k + 1)))) in
  let junk20 = List.init 10 (fun k -> ASSUME (le (lit (i 0)) (List.nth xs k))) in
  let ths20 = chain @ junk20 in
  check_cert "cert: 20 hyps across 11 variables"
    ths20 (le (List.nth xs 0) (List.nth xs 10))
    (fwd_prove_imps "chain20" ths20 (le (List.nth xs 0) (List.nth xs 10)));

  (* 9 assumptions, valid goal not implied: must fail closed, no Int_arith fallback *)
  let hz = ASSUME (le a (lit (i 0))) in
  let badths = hz :: junk 8 "n" in
  let badgoal = le (lit (i 1)) a in
  ignore (expect_failure "cert: unprovable goal refused as NOMATCH"
    (fun s -> starts_with "FWD_CERT_NOMATCH" s)
    (fun () -> fwd_prove_imps "bad" badths badgoal));
  ignore (expect_failure "cert: repeated unprovable goal refused as NOMATCH"
    (fun s -> starts_with "FWD_CERT_NOMATCH" s)
    (fun () -> fwd_prove_imps "bad2" badths badgoal));

  (* unsupported non-linear goal shape wrapped as guard *)
  let ngoal = le (mk_binop bridge_int_mul_tm a b) (lit (i 0)) in
  ignore (expect_failure "cert: non-linear goal wrapped as GUARD"
    (fun s -> starts_with "FWD_ARITH_GUARD" s)
    (fun () -> fwd_prove_imps "shape" badths ngoal));

  (* --- 4. Integer rounding inside the bounded certificate ----------- *)

  (* 2*x <= 1 over integers forces x <= 0 (rational LP allows 1/2). *)
  let two_a = mk_binop bridge_int_mul_tm (lit (i 2)) a in
  let h_round = ASSUME (le two_a (lit (i 1))) in
  let h_nonneg = ASSUME (le (lit (i 0)) a) in
  let ths_round = h_round :: h_nonneg :: junk 7 "r" in
  check_cert "round: 2*x<=1 & 0<=x gives x=0 (9 hyps)"
    ths_round (eq a (lit (i 0)))
    (fwd_prove_imps "round_eq" ths_round (eq a (lit (i 0))));

  (* 2*x <= 3 rounds to x <= 1. *)
  let h_round3 = ASSUME (le two_a (lit (i 3))) in
  let ths_round3 = h_round3 :: junk 8 "s" in
  check_cert "round: 2*x<=3 gives x<=1 (9 hyps)"
    ths_round3 (le a (lit (i 1)))
    (fwd_prove_imps "round_le" ths_round3 (le a (lit (i 1))));

  (* Negative floor: 2*x <= -1 rounds to x <= -1. *)
  let h_roundneg = ASSUME (le two_a (lit (i (-1)))) in
  let ths_roundneg = h_roundneg :: junk 8 "n" in
  check_cert "round: 2*x<=-1 gives x<=-1 (9 hyps)"
    ths_roundneg (le a (lit (i (-1))))
    (fwd_prove_imps "round_neg" ths_roundneg (le a (lit (i (-1)))));

  (* Equality integrality: 2*x = 1 is inconsistent over integers. *)
  let h_eq2 = ASSUME (eq two_a (lit (i 1))) in
  let ths_eq2 = h_eq2 :: junk 8 "e" in
  check_cert "round: 2*x=1 equality contradiction (9 hyps)"
    ths_eq2 (le a (lit (i 0)))
    (fwd_prove_imps "round_eq_contra" ths_eq2 (le a (lit (i 0))));

  (* Integrality-forced quotient atom: 3*x = y, 0<=y<=1, 0<=x -> x=0. *)
  let three_a = mk_binop bridge_int_mul_tm (lit (i 3)) a in
  let h_q1 = ASSUME (eq three_a b) in
  let h_q2 = ASSUME (le (lit (i 0)) b) in
  let h_q3 = ASSUME (le b (lit (i 1))) in
  let h_q4 = ASSUME (le (lit (i 0)) a) in
  let ths_q = h_q1 :: h_q2 :: h_q3 :: h_q4 :: junk 5 "q" in
  check_cert "round: 3*x=y & 0<=y<=1 gives x=0 (9 hyps)"
    ths_q (eq a (lit (i 0)))
    (fwd_prove_imps "quotient_atom" ths_q (eq a (lit (i 0))));

  (* --- 5. Exact integer interval decision outside the kernel -------- *)

  let x = var "ix" and y = var "iy" in
  let b0 = i 0 and b1 = i 1 and b10 = i 10 in
  let d_bin, lo_b, hi_b =
    fwd_cert_decide_atom [] [(x,(Some b0, Some b1))] x in
  check "decide: binary range is classified undecided"
    (d_bin = "binary" &&
     (match lo_b with Some u -> Num.eq_num u b0 | None -> false) &&
     (match hi_b with Some u -> Num.eq_num u b1 | None -> false));

  let row3 = [([(x, i 3); (y, i (-1))], i 0)] in
  let bnd = [(x,(Some b0, Some b10)); (y,(Some b0, Some b1))] in
  let d_dec, lo_d, _ =
    fwd_cert_decide_atom row3 bnd x in
  check "decide: 3*x=y & 0<=y<=1 forces x=0 exactly"
    (d_dec = "decided" &&
     (match lo_d with Some u -> Num.eq_num u b0 | None -> false));

  let d_unc, lo_u, hi_u =
    fwd_cert_decide_atom [] [(x,(Some b0, Some b10))] x in
  check "decide: non-binary range is explicitly uncertifiable"
    (d_unc = "uncertifiable" &&
     (match lo_u with Some u -> Num.eq_num u b0 | None -> false) &&
     (match hi_u with Some u -> Num.eq_num u b10 | None -> false));

  let row_inf = [([(x, i 2)], i (-1))] in
  let bnd_inf = [(x,(Some b0, Some b10))] in
  let d_inf, _, _ = fwd_cert_decide_atom row_inf bnd_inf x in
  check "decide: 2*x=1 is infeasible over integers"
    (d_inf = "infeasible");

  (* Bounded binary probe: pinning 0/1 and testing exact integer
     infeasibility yields the forced value; non-binary bounds refuse. *)
  let bnd_bin = [(x,(Some b0, Some b1))] in
  let row_one = [([(x, i 1)], i (-1))] in
  check "probe: x=1 forces 1 under 0..1 bounds"
    (match fwd_cert_probe_binary row_one bnd_bin x with
     | Some u -> Num.eq_num u b1 | None -> false);
  let row_zero = [([(x, i 1)], i 0)] in
  check "probe: x=0 forces 0 under 0..1 bounds"
    (match fwd_cert_probe_binary row_zero bnd_bin x with
     | Some u -> Num.eq_num u b0 | None -> false);
  check "probe: free binary target has no forced value"
    (fwd_cert_probe_binary [] bnd_bin x = None);
  check "probe: non-binary bounds refused"
    (fwd_cert_probe_binary row_one bnd_inf x = None)
;;

(* --- 5a2. Bounded proof-producing integer interval contradiction ---- *)

let () =
  let x = var "icx" and y = var "icy" in
  let z3 = i 0 and o1 = i 1 and t2 = i 2 and h3 = i 3 in
  let row_tm = eq (mk_binop bridge_int_mul_tm (lit h3) x) y in
  let row_th = ASSUME row_tm in
  let row_form = ([(x, h3); (y, i (-1))], z3) in
  let hxlo = ASSUME (le (lit z3) x) in
  let hxhi = ASSUME (le x (lit o1)) in
  let hylo = ASSUME (le (lit z3) y) in
  let hyhi = ASSUME (le y (lit t2)) in
  let tbl = [
    (x, (Some (z3, hxlo), Some (o1, hxhi)));
    (y, (Some (z3, hylo), Some (t2, hyhi)))
  ] in
  let bvals = [
    (x, (Some z3, Some o1));
    (y, (Some z3, Some t2))
  ] in
  let rows = [(row_th, row_form)] in
  check "int_plan: limits positive"
    (fwd_cert_int_row_limit > 0 && fwd_cert_int_atom_limit > 0 &&
     fwd_cert_int_fact_limit > 0 && fwd_cert_int_round_limit > 0);
  check "int_plan: row limit refuses"
    (fwd_cert_int_plan
       (List.init (fwd_cert_int_row_limit + 1) (fun _ -> row_form))
       bvals x o1 = None);
  check "int_plan: infeasible pin yields contradiction plan"
    (match fwd_cert_int_plan [row_form] bvals x o1 with
     | Some (at, fs, nf, l, h) ->
         Array.length at >= 2 && nf > 0 && l >= 0 && h >= 0 && l < nf && h < nf
     | None -> false);
  check "int_plan: feasible pin yields no plan"
    (fwd_cert_int_plan [row_form] bvals x z3 = None);
  let ne_opt = fwd_cert_interval_contradiction rows tbl x o1 in
  check "int_contra: infeasible pin yields negation theorem"
    (match ne_opt with
     | Some th ->
         (match concl th with
          | Comb(Const("~", _), b) -> aconv b (eq x (lit o1))
          | _ -> false)
     | None -> false);
  (match ne_opt with
   | Some th ->
       let allowed = [row_tm; concl hxlo; concl hxhi; concl hylo; concl hyhi] in
       check "int_contra: hypotheses drawn from inputs"
         (List.for_all (fun h -> List.exists (aconv h) allowed) (hyp th));
       check "int_contra: stamps bounded"
         (List.for_all (fun s -> List.mem s [1; 2; 3]) (stamp_of th));
       (match fwd_cert_force_value_from_contradiction x z3 hxlo hxhi th with
        | Some fth ->
            check "int_force: derives forced binary value"
              (aconv (concl fth) (eq x (lit z3)));
            check "int_force: hypotheses drawn from inputs"
              (List.for_all (fun h -> List.exists (aconv h) allowed) (hyp fth));
            check "int_force: stamps bounded"
              (List.for_all (fun s -> List.mem s [1; 2; 3]) (stamp_of fth))
        | None -> check "int_force: derives forced binary value" false)
   | None -> check "int_contra: hypotheses drawn from inputs" false);
  check "int_contra: feasible pin yields none"
    (fwd_cert_interval_contradiction rows tbl x z3 = None);
  check "int_force: non-binary value refused"
    (fwd_cert_force_value_from_contradiction x t2 hxlo hxhi
       (match ne_opt with Some th -> th | None -> ASSUME `F`) = None)
;;

(* --- 5a3. Generic paired binary-atom inference (T11.138) ---------- *)

let () =
  let x = var "px" and y = var "py" and u = var "paux" and v = var "paux2" in
  let z0 = i 0 and o1 = i 1 and mod5 = i 5 in
  let bin_tbl vars =
    List.concat (List.map (fun a ->
      let lo = ASSUME (le (lit z0) a) in
      let hi = ASSUME (le a (lit o1)) in
      [(a, (Some(z0,lo), Some(o1,hi)))]) vars) in
  let row_of_form form =
    let (xs,c) = form in
    let lhs = bridge_lf_term (xs, fwd_zero) in
    let rhs = bridge_int_lit (Num.minus_num c) in
    (ASSUME (mk_eq(lhs, rhs)), form) in
  let tbl = bin_tbl [x;y;u;v] in
  let rows = [
    row_of_form ([(x, i 1); (u, i 1)], i (-1));
    row_of_form ([(y, i 1); (v, i 1)], i (-1));
    row_of_form ([(u, i 1); (v, i 1)], i (-1));
  ] in
  let residual = ([(x, i 2); (y, i 2); (u, i 5)], i 3) in
  let allowed =
    List.map (fun (th,_) -> concl th) rows @
    List.concat (List.map (fun (_,(lo,hi)) ->
      (match lo with Some(_,th) -> [concl th] | None -> []) @
      (match hi with Some(_,th) -> [concl th] | None -> [])) tbl) in
  let check_stamps name th =
    check (name ^ ": stamps bounded")
      (List.for_all (fun s -> List.mem s [1;2;3]) (stamp_of th)) in
  let check_hyps allowed name th =
    check (name ^ ": hypotheses from inputs only")
      (List.for_all (fun h -> List.exists (aconv h) allowed) (hyp th)) in
  let check_hyps_inputs = check_hyps allowed in
  (match fwd_pair_refute_assignment rows tbl [(x,z0);(y,z0)] with
   | Some th ->
       let shape_ok = match concl th with
         | Comb(Comb(Const("==>",_),_),_) -> true
         | _ -> false in
       check "pair: excluded (0,0) assignment refuted implication" shape_ok;
       check_hyps_inputs "pair refute" th;
       check_stamps "pair refute" th
   | None -> check "pair: excluded (0,0) assignment refuted implication" false);
  check "pair: feasible (0,1) assignment not refuted"
    (fwd_pair_refute_assignment rows tbl [(x,z0);(y,o1)] = None);
  let derived = fwd_pair_infer_rows rows tbl residual mod5 [x;y] in
  check "pair: derives exactly one shared-sum row" (List.length derived = 1);
  (match derived with
   | [(th,form)] ->
       check "pair: conclusion is x + y = 1"
         (aconv (concl th) (mk_eq(mk_binop bridge_int_add_tm x y, lit o1)));
       check "pair: form is x + y - 1"
         (let (xs,c) = form in
          Num.eq_num (bridge_lf_coeff x xs) (i 1) &&
          Num.eq_num (bridge_lf_coeff y xs) (i 1) &&
          List.length xs = 2 && Num.eq_num c (i (-1)));
       check_hyps_inputs "pair derived" th;
       check_stamps "pair derived" th;
       check "pair: derived fact is not unconditional" (hyp th <> [])
   | _ -> check "pair: conclusion is x + y = 1" false);
  (* Singleton group forces u = 0. *)
  let rows_u = [row_of_form ([(u, i 1); (v, i 1)], i 0)] in
  let tbl_u = bin_tbl [u;v] in
  let residual_u = ([(u, i 3)], i 0) in
  let allowed_u =
    List.map (fun (th,_) -> concl th) rows_u @
    List.concat (List.map (fun (_,(lo,hi)) ->
      (match lo with Some(_,th) -> [concl th] | None -> []) @
      (match hi with Some(_,th) -> [concl th] | None -> [])) tbl_u) in
  let derived_u = fwd_pair_infer_rows rows_u tbl_u residual_u mod5 [u] in
  check "singleton: derives one forced-zero row" (List.length derived_u = 1);
  (match derived_u with
   | [(th,form)] ->
       check "singleton: conclusion is u = 0"
         (aconv (concl th) (mk_eq(u, lit z0)));
       check "singleton: form is u"
         (Num.eq_num (bridge_lf_coeff u (fst form)) (i 1) &&
          List.length (fst form) = 1 && Num.eq_num (snd form) z0);
       check_hyps allowed_u "singleton derived" th;
       check_stamps "singleton derived" th
   | _ -> check "singleton: conclusion is u = 0" false);
  (* Unconstrained binary pair has no shared sum: no fact derived. *)
  check "pair: free binary atoms derive no shared sum"
    (fwd_pair_infer_rows [] (bin_tbl [x;y])
       ([(x, i 2); (y, i 2)], i 3) mod5 [x;y] = []);
  (* Width ordering: unbounded is widest, then finite widths descending. *)
  let w1 = var "pw1" and w2 = var "pw2" and wtop = var "pwt" in
  let tbl_w = [
    (w1, (Some(z0, ASSUME (le (lit z0) w1)),
          Some(o1, ASSUME (le w1 (lit o1)))));
    (w2, (Some(z0, ASSUME (le (lit z0) w2)),
          Some(i 3, ASSUME (le w2 (lit (i 3))))));
  ] in
  let order = fwd_pair_order_atoms tbl_w [w1; wtop; w2] in
  check "pair: atom width order widest first (unbounded widest)"
    (match order with
     | [a;b;c] -> aconv a wtop && aconv b w2 && aconv c w1
     | _ -> false)
;;

(* --- 5a4. Explanation-producing conflict generalisation (T11.138.T2) --- *)

let () =
  let x = var "ex_x" and z = var "ex_z" in
  let z0 = i 0 and o1 = i 1 and five = i 5 in
  let bounds = [
    (x, (Some z0, Some o1));
    (z, (Some z0, Some five));
  ] in
  let form = ([(x, i 2); (z, i 1)], i (-1)) in
  let ex = fwd_cert_explain [form] bounds x o1 in
  check "explain: contradiction explanation returned and verified"
    (match ex with Some (_, verified) -> verified | None -> false);
  (match ex with
   | Some (premises, _) ->
       check "explain: includes used row, pin and lower bound"
         (List.exists (fwd_cert_prem_eq (fcp_row 0)) premises &&
          List.exists (fwd_cert_prem_eq (fcp_pin x o1)) premises &&
          List.exists (fwd_cert_prem_eq (fcp_bound z 0)) premises);
       check "explain: excludes unused upper bound"
         (not (List.exists (fwd_cert_prem_eq (fcp_bound z 1)) premises))
   | None ->
       check "explain: includes used row, pin and lower bound" false;
       check "explain: excludes unused upper bound" false);
  check "explain: feasible pin yields no conflict"
    (fwd_cert_explain [form] bounds x z0 = None);
  (* Cross-residue shared-sum inference over arbitrary names. *)
  let a = var "cx_a" and b = var "cx_b" and u = var "cx_u" and v = var "cx_v" in
  let bin_tbl vars =
    List.concat (List.map (fun a ->
      let lo = ASSUME (le (lit z0) a) in
      let hi = ASSUME (le a (lit o1)) in
      [(a, (Some(z0,lo), Some(o1,hi)))]) vars) in
  let row_of_form form =
    let (xs,c) = form in
    (ASSUME (mk_eq(bridge_lf_term (xs, fwd_zero), bridge_int_lit (Num.minus_num c))), form) in
  let tbl = bin_tbl [a;b;u;v] in
  let rows = [
    row_of_form ([(a, i 1); (u, i 1)], i (-1));
    row_of_form ([(b, i 1); (v, i 1)], i (-1));
    row_of_form ([(u, i 1); (v, i 1)], i (-1));
  ] in
  let residual = ([(a, i 2); (b, i 3); (u, i 5)], i 0) in
  let cross = fwd_cross_pair_infer_rows rows tbl residual (i 5) [a;b] in
  check "cross-residue: derives one shared-sum row" (List.length cross = 1);
  (match cross with
   | [(th,form)] ->
       check "cross-residue: conclusion is a + b = 1"
         (aconv (concl th) (mk_eq(mk_binop bridge_int_add_tm a b, lit o1)));
       check "cross-residue: form is a + b - 1"
         (Num.eq_num (bridge_lf_coeff a (fst form)) (i 1) &&
          Num.eq_num (bridge_lf_coeff b (fst form)) (i 1) &&
          List.length (fst form) = 2 && Num.eq_num (snd form) (i (-1)));
       check "cross-residue: hypotheses from inputs only"
         (let allowed = List.map (fun (t,_) -> concl t) rows @
            List.concat (List.map (fun (_,(lo,hi)) ->
              (match lo with Some(_,t) -> [concl t] | None -> []) @
              (match hi with Some(_,t) -> [concl t] | None -> [])) tbl) in
          List.for_all (fun h -> List.exists (aconv h) allowed) (hyp th))
   | _ -> check "cross-residue: conclusion is a + b = 1" false);
  (* Forced-binary probing over any certified 0/1 atom (not only bad). *)
  let t = var "fc_t" and w = var "fc_w" in
  let tbl_f = [
    (t, (Some(z0, ASSUME (le (lit z0) t)),
         Some(o1, ASSUME (le t (lit o1)))));
    (w, (Some(z0, ASSUME (le (lit z0) w)),
         Some(z0, ASSUME (le w (lit z0)))));
  ] in
  let rows_f = [row_of_form ([(t, i 1); (w, i 1)], i 0)] in
  let forced = fwd_forced_binary_infer_rows rows_f tbl_f [t;w] (i 5) in
  check "forced-binary: derives one forced equality" (List.length forced = 1);
  (match forced with
   | [(th,form)] ->
       check "forced-binary: conclusion is t = 0"
         (aconv (concl th) (mk_eq(t, lit z0)));
       check "forced-binary: form is t"
         (Num.eq_num (bridge_lf_coeff t (fst form)) (i 1) &&
          List.length (fst form) = 1 && Num.eq_num (snd form) z0)
   | _ -> check "forced-binary: conclusion is t = 0" false);
  (* Non-binary bound/affine residual elimination. *)
  let wb = var "nb_w" and y = var "nb_y" in
  let tbl_nb = [
    (wb, (Some(z0, ASSUME (le (lit z0) wb)),
          Some(i 100, ASSUME (le wb (lit (i 100))))));
    (y, (Some(z0, ASSUME (le (lit z0) y)),
         Some(o1, ASSUME (le y (lit o1)))));
  ] in
  let residual_nb = ([(wb, i 2)], i 0) in
  let rows_nb = [row_of_form ([(wb, i 1); (y, i 5)], i 0)] in
  let reduced = fwd_nonbinary_affine_eliminate rows_nb tbl_nb residual_nb (i 5) in
  check "nonbinary-affine: eliminates non-binary leftover when bad count drops"
    (not (List.exists (fun (a,k) -> aconv a wb &&
         not (Num.eq_num (Num.mod_num k (i 5)) fwd_zero)) (fst reduced)) &&
     List.for_all (fun (_,k) ->
         Num.eq_num (Num.mod_num k (i 5)) fwd_zero) (fst reduced))
;;

(* --- 5b. Bounded linear contradiction core ------------------------ *)

let () =
  check "lc: limits positive"
    (fwd_lc_row_limit > 0 && fwd_lc_atom_limit > 0 &&
     fwd_lc_free_limit > 0 && fwd_lc_constraint_limit > 0 &&
     fwd_lc_cell_limit > 0);
  check "lc: atom limit refuses"
    (fwd_lc_rref (fwd_lc_atom_limit + 1) [||] = None);
  check "lc: rref free/pivot split"
    (match fwd_lc_rref 2 [| ([(0, i 2); (1, i 1)], i (-2)) |] with
     | Some ([f], expr) ->
         f = 1 && expr.(0) <> None && expr.(1) = None
     | _ -> false);
  let rows_bad = [| ([(0, i 1); (1, i 1)], i (-3)) |] in
  let box = [| (0, 0, i 0); (0, 1, i 1); (1, 0, i 0); (1, 1, i 1) |] in
  check "lc: infeasible box yields certificate"
    (match fwd_lc_contradiction 2 rows_bad box with
     | Some (rs, bs) -> rs <> [] && bs <> []
     | None -> false);
  let rows_ok = [| ([(0, i 1); (1, i 1)], i (-1)) |] in
  check "lc: feasible box yields none"
    (fwd_lc_contradiction 2 rows_ok box = None);
  let empty_box = [| (0, 0, i 1); (0, 1, i 0) |] in
  check "lc: contradictory free bounds yield certificate"
    (match fwd_lc_contradiction 1 [||] empty_box with
     | Some _ -> true
     | None -> false);
  check "lc: consistent free bounds yield none"
    (fwd_lc_contradiction 1 [||] [| (0, 0, i 0); (0, 1, i 1) |] = None);
  (* Unit-slack rational cycle: u = z - y + 1, y = 2x, 2x = z - w with
     u,w pinned to 0.  Interval propagation walks the upper bound down one
     unit per round; the exact Farkas closure finds the contradiction at once. *)
  let cycle_rows = [|
    ([(3, i 1); (2, i (-1)); (1, i 1)], i (-1));
    ([(1, i 1); (0, i (-2))], i 0);
    ([(0, i 2); (2, i (-1)); (4, i 1)], i 0);
  |] in
  let cycle_box = [|
    (0, 0, i 0); (0, 1, i 500);
    (1, 0, i 0); (1, 1, i 500);
    (2, 0, i 0); (2, 1, i 500);
    (3, 0, i 0); (3, 1, i 0);
    (4, 0, i 0); (4, 1, i 0);
  |] in
  check "lc: non-convergent unit-slack cycle yields exact rational contradiction"
    (match fwd_lc_contradiction 5 cycle_rows cycle_box with
     | Some (rs, bs) -> rs <> [] && bs <> []
     | None -> false)
;;

(* --- 6. Failed-proof transient heap reclaim (T11.124.2) ------------ *)

let () =
  check "failure: short message unchanged"
    (fwd_truncate_failure_message "abc" = "abc");
  let longmsg = String.make (fwd_failure_message_limit + 100) 'x' in
  let tr = fwd_truncate_failure_message longmsg in
  check "failure: long message truncated preserving prefix"
    (String.length tr < String.length longmsg &&
     String.length tr > fwd_failure_message_limit &&
     String.sub tr 0 8 = "xxxxxxxx" &&
     contains "(truncated 100 bytes)" tr);
  ignore (Gc.full_major ());
  let before = (Gc.quick_stat ()).Gc.live_words in
  let holder = ref (Some (Array.make (8 * 1024 * 1024) 0)) in
  (* Large arrays are allocated directly in the major heap, where
     quick_stat live_words is refreshed at the next collection.  Force one
     major collection (the holder keeps the array live) so the transient
     growth measurement is deterministic rather than GC-schedule dependent. *)
  ignore (Gc.full_major ());
  let big_quick = (Gc.quick_stat ()).Gc.live_words in
  let growth_bytes = (big_quick - before) * (Sys.word_size / 8) in
  holder := None;
  let rc0 = !fwd_reclaim_count in
  fwd_reclaim_after_failure before;
  let after_quick = (Gc.quick_stat ()).Gc.live_words in
  let after_bytes = (after_quick - before) * (Sys.word_size / 8) in
  check "reclaim: helper triggers on >32 MiB transient growth"
    (growth_bytes >= 32 * 1024 * 1024 && !fwd_reclaim_count = rc0 + 1);
  check "reclaim: full major GC removes transient garbage"
    (after_bytes < 8 * 1024 * 1024);
  let rc1 = !fwd_reclaim_count in
  fwd_reclaim_after_failure before;
  check "reclaim: no collection below threshold"
    (!fwd_reclaim_count = rc1);
;;

(* --- 7. Generic word-operation linearisation facts (T11.126) -------- *)

let dest_val_word tm =
  match tm with
  | Comb(Const("int_of_num",_), Comb(Const("val",_), w)) -> w
  | _ -> failwith "dest_val_word: not &(val w)";;

let word_head_is name w =
  match w with
  | Comb(Const(nm,_),_) when nm = name -> true
  | Comb(Comb(Const(nm,_),_),_) when nm = name -> true
  | _ -> false;;

let rec find_val_word name tm =
  match tm with
  | Comb(Const("int_of_num",_), Comb(Const("val",_), w))
      when word_head_is name w -> w
  | Comb(a,b) ->
      (try find_val_word name a with Failure _ -> find_val_word name b)
  | Abs(_,b) -> find_val_word name b
  | _ -> failwith ("find_val_word: " ^ name);;

let () =
  let word_lemmas = [
    ("FWD_VAL_WORD_NOT_ZERO", FWD_VAL_WORD_NOT_ZERO);
    ("FWD_VAL_WORD_NOT", FWD_VAL_WORD_NOT);
    ("FWD_VAL_WORD_NOT_CONST", FWD_VAL_WORD_NOT_CONST);
    ("FWD_VAL_WORD_AND_BINARY", FWD_VAL_WORD_AND_BINARY);
    ("FWD_BITVAL_TRUE", FWD_BITVAL_TRUE);
    ("FWD_BITVAL_FALSE", FWD_BITVAL_FALSE);
    ("FWD_MASK_AND_EQ", FWD_MASK_AND_EQ);
    ("FWD_MASK_AND_WORD", FWD_MASK_AND_WORD);
    ("FWD_VAL_DIVMOD_SUBWORD", FWD_VAL_DIVMOD_SUBWORD);
    ("FWD_WORD_AND_MASK_SUBWORD", FWD_WORD_AND_MASK_SUBWORD);
    ("FWD_VAL_MASK_LOW_HALF", FWD_VAL_MASK_LOW_HALF);
    ("FWD_VAL_MASK_LOW_HALF_SYM", FWD_VAL_MASK_LOW_HALF_SYM);
    ("FWD_VAL_SHL_LOW", FWD_VAL_SHL_LOW);
    ("FWD_VAL_SUBWORD_JOIN_SPLIT", FWD_VAL_SUBWORD_JOIN_SPLIT);
    ("FWD_VAL_WORD_SUB_ZERO", FWD_VAL_WORD_SUB_ZERO);
    ("FWD_VAL_USHR_HI_INT", FWD_VAL_USHR_HI_INT);
    ("FWD_MASK_AND_WORD_SYM", FWD_MASK_AND_WORD_SYM);
    ("FWD_INT_QUOTIENT_NONNEG", FWD_INT_QUOTIENT_NONNEG);
    ("FWD_INT_BINARY_CASES", FWD_INT_BINARY_CASES);
  ] in
  List.iter (fun (name,th) ->
      check ("word: " ^ name ^ " closed") (hyp th = []);
      check ("word: " ^ name ^ " stamps bounded")
        (List.for_all (fun s -> List.mem s [1;2;3]) (stamp_of th)))
    word_lemmas;

  let wnot = dest_val_word (lhand (concl FWD_VAL_WORD_NOT_ZERO)) in
  check "word_op: not shape" (fwd_word_op_shape wnot = "not");
  let word0 = rand wnot in
  let wordc = rator word0 in
  let wty = type_of word0 in
  let wx = mk_var("wx", wty) in
  check "word: word 0 is constant" (fwd_is_word_const_tm word0);
  check "word: variable is not constant" (not (fwd_is_word_const_tm wx));

  let body = snd (strip_forall (concl FWD_VAL_WORD_AND_BINARY)) in
  let (_, aconcl) = dest_imp body in
  let andterm = dest_val_word (lhand aconcl) in
  check "word_op: symbolic and shape"
    (fwd_word_op_shape andterm = "and_symbolic");
  let andc = rator(rator andterm) in
  let maskw = rand(rator andterm) in
  let wordc2 = rator maskw in
  let xv = rand andterm in
  let wnum n = mk_comb(wordc2, mk_numeral(Num.num_of_int n)) in
  let aleft = mk_comb(mk_comb(andc, wnum 3), xv) in
  let aright = mk_comb(mk_comb(andc, xv), wnum 3) in
  check "word_op: and_const_left"
    (fwd_word_op_shape aleft = "and_const_left");
  check "word_op: and_const_right"
    (fwd_word_op_shape aright = "and_const_right");
  check "word_op: symbolic and and_const shapes differ"
    (fwd_word_op_shape aleft <> fwd_word_op_shape andterm);

  let xorself = find_val_word "word_xor" (concl VAL_XOR_AND_XOR) in
  check "word_op: xor_and_self shape"
    (fwd_word_op_shape xorself = "xor_and_self");
  let xor_c = rator(rator xorself) in
  let xv2 = rand xorself in
  let yv2 = mk_var("wy", type_of xv2) in
  let xconst = mk_comb(wordc, mk_numeral(Num.num_of_int 3)) in
  let xconst2 = mk_comb(wordc, mk_numeral(Num.num_of_int 1)) in
  let xorr_const = mk_comb(mk_comb(xor_c, xconst), xconst2) in
  let xorr_sym = mk_comb(mk_comb(xor_c, xv2), yv2) in
  check "word_op: xor_const shape"
    (fwd_word_op_shape xorr_const = "xor_const");
  check "word_op: xor_symbolic shape"
    (fwd_word_op_shape xorr_sym = "xor_symbolic");

  let shl = find_val_word "word_shl" (concl FWD_VAL_SHL_LOW) in
  check "word_op: shl shape" (fwd_word_op_shape shl = "shl");
  let ushr = find_val_word "word_ushr" (concl FWD_VAL_USHR_HI_INT) in
  check "word_op: ushr shape" (fwd_word_op_shape ushr = "ushr");
  let subw = find_val_word "word_subword" (concl FWD_VAL_SUBWORD_JOIN_SPLIT) in
  check "word_op: subword shape" (fwd_word_op_shape subw = "subword");

  let bit_atom name =
    mk_comb(bridge_int_of_num_tm,
      mk_comb(mk_const("bitval",[]), mk_var(name, `:bool`))) in
  let b1 = bit_atom "sb1" and b2 = bit_atom "sb2" and b3 = bit_atom "sb3"
  and b4 = bit_atom "sb4" and b5 = bit_atom "sb5" in
  check "split: limit is 4" (fwd_split_limit = 4);
  let (tag3, bs3, n3) = fwd_split_plan 4 [b1;b2;b3] in
  check "split: 3 bit atoms plans split"
    (tag3 = "split" && n3 = 3 && List.length bs3 = 3);
  let (tag5, _, n5) = fwd_split_plan 4 [b1;b2;b3;b4;b5] in
  check "split: 5 bit atoms refused" (tag5 = "refuse" && n5 = 5);
  let (tagn, _, nn) = fwd_split_plan 4 [var "notbit"] in
  check "split: non-bit atoms plan none" (tagn = "none" && nn = 0);

  check "word: quotient_signed divisible constant"
    (let (xq, qc) = fwd_quotient_signed (i 3) ([], i 6) in
     xq = [] && Num.eq_num qc (i 2));
 ignore (expect_failure "word: quotient_signed non-multiple refused"
    (fun s -> starts_with "FWD_REAL: residual is not a multiple of the modulus" s)
    (fun () -> fwd_quotient_signed (i 3) ([], i 1)));
;;

(* --- 8. T11.134.14 stage B: generic binary-atom elimination and
       synthetic add/sub carry-chain fixtures of length 2..9, with and
       without a final select flag. ---------------------------------- *)

let () =
  let bit_atom name =
    mk_comb(bridge_int_of_num_tm,
      mk_comb(mk_const("bitval",[]), mk_var(name, `:bool`))) in
  let b64 = Num.power_num (i 2) (i 64) in
  let one = fwd_one and minus_one = Num.minus_num fwd_one in
  let row_of_form form =
    let lhs = bridge_lf_term (fst form, fwd_zero) in
    let rhs = bridge_int_lit (Num.minus_num (snd form)) in
    let tm = mk_eq(lhs, rhs) in
    (ASSUME tm, form, tm) in
  let make_chain kind n with_select =
    let tag = Printf.sprintf "fi_%s_%d_%s" kind n
        (if with_select then "sel" else "nosel") in
    let carries = List.init (n + 1) (fun k ->
        bit_atom (Printf.sprintf "%s_c%d" tag k)) in
    let xs = List.init n (fun k -> var (Printf.sprintf "%s_x%d" tag k)) in
    let ys = List.init n (fun k -> var (Printf.sprintf "%s_y%d" tag k)) in
    let rows = List.init n (fun idx ->
        let c_in = List.nth carries idx in
        let c_out = List.nth carries (idx + 1) in
        let x = List.nth xs idx and y = List.nth ys idx in
        let form = if kind = "add" then
            ([(c_out, b64); (x, one); (y, minus_one); (c_in, minus_one)],
             fwd_zero)
          else
            ([(x, one); (c_in, one); (y, minus_one);
              (c_out, Num.minus_num b64)], fwd_zero) in
        row_of_form form) in
    let rows = if with_select then begin
        let c_n = List.nth carries n in
        let sel = bit_atom (Printf.sprintf "%s_sel" tag) in
        let form = ([(c_n, one); (sel, one)], minus_one) in
        rows @ [row_of_form form]
      end else rows in
    let targets = List.filteri (fun idx _ -> idx > 0) carries in
    (rows, targets, carries) in
  let check_chain kind n with_select =
    let (rows_triples, targets, _) = make_chain kind n with_select in
    let rows = List.map (fun (r,form,_) -> (r, form)) rows_triples in
    let source_hyps = List.map (fun (_,_,tm) -> tm) rows_triples in
    let (status, new_rows) = fwd_eliminate_binary_rows rows targets in
    let label = Printf.sprintf "chain: %s n=%d %s" kind n
        (if with_select then "with select" else "without select") in
    let status_ok =
      if with_select then status = "added" && List.length new_rows = 1
      else status = "none" && new_rows = [] in
    if not status_ok then
      Printf.printf "  status=%s new_rows=%d\n%!" status (List.length new_rows);
    check (label ^ " elimination status") status_ok;
    if with_select && new_rows <> [] then begin
      let (th, form) = List.hd new_rows in
      check (label ^ " derived row target columns zero")
        (List.for_all (fun a ->
             Num.eq_num (bridge_lf_coeff a (fst form)) fwd_zero) targets);
      check (label ^ " derived row linear form matches theorem")
        (match fwd_elim_row_form th with
         | Some f -> fwd_elim_form_eq f form
         | None -> false);
      check (label ^ " derived row hypotheses bounded to sources")
        (List.for_all (fun h -> List.exists (aconv h) source_hyps) (hyp th))
    end;
    let (plan_tag, _, plan_n) = fwd_split_plan fwd_split_limit targets in
    check (label ^ " split plan respects fixed limit")
      (plan_n = n &&
       (if n > fwd_split_limit then plan_tag = "refuse"
        else plan_tag = "split"))
  in
  List.iter (fun kind ->
      List.iter (fun with_select ->
          for n = 2 to 9 do check_chain kind n with_select done)
        [false; true])
    ["add"; "sub"];

  (* Structural select-pair detection and target ordering (carries first,
     select flags last), plus generic power-of-two mask exponent detection. *)
  let s1 = bit_atom "sel_t1" and s2 = bit_atom "sel_t2"
  and s3 = bit_atom "sel_t3" and s4 = bit_atom "sel_t4" in
  let pair_rows = [
    (TRUTH, ([(s1, one); (s2, one)], minus_one));
    (TRUTH, ([(s3, minus_one); (s4, minus_one)], one));
    (TRUTH, ([(s1, one); (s2, minus_one)], fwd_zero));
  ] in
  let pairs = fwd_elim_pair_atoms pair_rows in
  check "select: structural one-hot pairs detected in row order"
    (List.length pairs = 4 &&
     List.for_all2 aconv pairs [s1; s2; s3; s4]);
  let ordered = fwd_elim_target_order [s1; s3] [s2; s4] in
  check "select: target ordering puts carries before select flags"
    (List.length ordered = 4 &&
     List.for_all2 aconv ordered [s1; s3; s2; s4]);
  let ordered2 = fwd_elim_target_order [s1; s2; s3] [s2; s4] in
  check "select: target ordering removes duplicate select atoms"
    (List.length ordered2 = 4 &&
     List.for_all2 aconv ordered2 [s1; s3; s2; s4]);
  check "mask: power-of-two-minus-one exponents detected"
    (fwd_elim_mask_exponent (Num.num_of_int 3) 64 = Some 2 &&
     fwd_elim_mask_exponent (Num.num_of_int 4294967295) 64 = Some 32 &&
     fwd_elim_mask_exponent (Num.num_of_int 5) 64 = None &&
     fwd_elim_mask_exponent (Num.num_of_int 3) 1 = None);

  (* Diagnostic dump formatting helpers (T11.135.1): exact rational text and
     newline flattening for the line-oriented branch dump format. *)
  check "dump: flat replaces newlines and keeps text"
    (fwd_dump_flat "a\nb\r\nc" = "a b  c");
  check "dump: num prints integers and fractions deterministically"
    (fwd_dump_num (i 0) = "0" &&
     fwd_dump_num (i (-7)) = "-7" &&
     fwd_dump_num (Num.div_num (i 1) (i 2)) = "1/2" &&
     fwd_dump_num (Num.div_num (i (-3)) (i 4)) = "-3/4");

  (* Bounded cap refusals and primitive normalization. *)
  let (rows3, targets3, _) = make_chain "add" 3 true in
  let rows3 = List.map (fun (r,form,_) -> (r, form)) rows3 in
  let (st_cols, out_cols) =
    fwd_eliminate_binary_rows ~max_columns:2 rows3 targets3 in
  check "elim: column cap refuses"
    (st_cols = "cap_columns" && out_cols = []);
  let (st_rows, out_rows) =
    fwd_eliminate_binary_rows ~max_rows:1 rows3 targets3 in
  check "elim: relevant row cap refuses"
    (st_rows = "cap_rows" && out_rows = []);
  let (st_added, out_added) =
    fwd_eliminate_binary_rows ~max_added:0 rows3 targets3 in
  check "elim: added row cap refuses"
    (st_added = "cap_added" && out_added = []);
  let (st_total, out_total) =
    fwd_eliminate_binary_rows ~max_total_rows:2 rows3 targets3 in
  check "elim: total row cap refuses"
    (st_total = "cap_total_rows" && out_total = []);
  check "elim: caps are positive"
    (fwd_elim_max_columns > 0 && fwd_elim_max_rows > 0 &&
     fwd_elim_max_added > 0 && fwd_elim_max_total_rows > 0 &&
     fwd_elim_max_rounds > 0);
  check "elim: added row cap raised to bounded 64"
    (fwd_elim_max_added = 64);

  (* T11.135.1 continuation: a raw nullspace basis larger than the remaining
     budget must be filtered by proportional/duplicate row checks and admit
     only genuinely new primitive rows up to the budget (never discarding the
     whole call, never exceeding the cap).  Target t, rows: duplicate of row 1,
     a 2x multiple of row 1, and two genuinely new rows.  Nullspace dimension
     4 with 2 new rows. *)
  let et = var "et_t" and ex1 = var "et_x1"
  and ex2 = var "et_x2" and ex3 = var "et_x3" in
  let et_form f = row_of_form f in
  let et_rows_triples = [
    et_form ([(et, one); (ex1, one)], fwd_zero);
    et_form ([(et, one); (ex1, one)], fwd_zero);
    et_form ([(et, i 2); (ex1, i 2)], fwd_zero);
    et_form ([(et, one); (ex2, one)], fwd_zero);
    et_form ([(et, one); (ex3, one)], fwd_zero);
  ] in
  let et_rows = List.map (fun (r,form,_) -> (r, form)) et_rows_triples in
  let et_hyps = List.map (fun (_,_,tm) -> tm) et_rows_triples in
  let et_check_admitted rows expected =
    List.length rows = expected &&
    List.for_all (fun (th, form) ->
        Num.eq_num (bridge_lf_coeff et (fst form)) fwd_zero &&
        (match fwd_elim_row_form th with
         | Some f -> fwd_elim_form_eq f form
         | None -> false) &&
        List.for_all (fun h -> List.exists (aconv h) et_hyps) (hyp th) &&
        (let g = List.fold_left (fun acc (_,k) ->
             if Num.eq_num k fwd_zero then acc
             else let ak = Num.abs_num k in
               if Num.eq_num acc fwd_zero then ak else gcd_num acc ak)
             fwd_zero (fst form) in
         let g = if Num.eq_num g fwd_zero then Num.abs_num (snd form) else g in
         Num.eq_num g fwd_one)) rows in
  let (st_ef1, out_ef1) =
    fwd_eliminate_binary_rows ~max_added:1 et_rows [et] in
  check "elim: raw basis over budget filters to one new row"
    (st_ef1 = "added" && et_check_admitted out_ef1 1);
  let (st_ef2, out_ef2) =
    fwd_eliminate_binary_rows ~max_added:2 et_rows [et] in
  check "elim: raw basis over budget admits up to budget"
    (st_ef2 = "added" && et_check_admitted out_ef2 2);
  let (st_efall, out_efall) =
    fwd_eliminate_binary_rows et_rows [et] in
  check "elim: duplicate and proportional rows skipped"
    (st_efall = "added" && et_check_admitted out_efall 2);
  check "elim: deterministic admitted order prefix"
    ((match out_ef1, out_efall with
      | [(_, f1)], (_, f2) :: _ -> fwd_elim_form_eq f1 f2
      | _ -> false) &&
     (match out_ef2, out_efall with
      | [f1; f2], [g1; g2] ->
          fwd_elim_form_eq (snd f1) (snd g1) &&
          fwd_elim_form_eq (snd f2) (snd g2)
      | _ -> false));
  let (st_ef0, out_ef0) =
    fwd_eliminate_binary_rows ~max_added:0 et_rows [et] in
  check "elim: zero added budget refuses without rows"
    (st_ef0 = "cap_added" && out_ef0 = []);
  check "elim: admitted rows are distinct new forms"
    (match out_efall with
     | [(_, f1); (_, f2)] ->
         not (fwd_elim_form_eq f1 f2) &&
         not (fwd_elim_forms_proportional f1 f2)
     | _ -> false);

  let (st_scaled, out_scaled) =
    let (rows_triples, targets, _) = make_chain "sub" 3 true in
    let double_form form =
      (List.map (fun (a,k) -> (a, Num.mult_num (i 2) k)) (fst form),
       Num.mult_num (i 2) (snd form)) in
    let rows = List.map (fun ((r_ignored, form, _)) ->
        ignore r_ignored;
        let f2 = double_form form in
        let lhs = bridge_lf_term (fst f2, fwd_zero) in
        let rhs = bridge_int_lit (Num.minus_num (snd f2)) in
        (ASSUME (mk_eq(lhs, rhs)), f2)) rows_triples in
    fwd_eliminate_binary_rows rows targets in
  if not (st_scaled = "added" && List.length out_scaled = 1) then
    Printf.printf "  scaled status=%s new_rows=%d\n%!" st_scaled
      (List.length out_scaled);
  check "elim: scaled rows normalize to primitive row"
    (st_scaled = "added" && List.length out_scaled = 1 &&
     (let (th_ignored, form) = List.hd out_scaled in
      ignore th_ignored;
      let g = List.fold_left (fun acc (_,k) ->
          if Num.eq_num k fwd_zero then acc
          else let ak = Num.abs_num k in
            if Num.eq_num acc fwd_zero then ak else gcd_num acc ak)
          fwd_zero (fst form) in
      let g = if Num.eq_num g fwd_zero then Num.abs_num (snd form) else g in
      Num.eq_num g fwd_one))
;;

(* --- 9. Adjacent-range / offset-binary split support (T11.135.1) ----- *)

let () =
  let p32 = Num.power_num (i 2) (i 32) in
  let a0 = Num.sub_num p32 fwd_one in
  let x = var "adj_x" in

  (* Pure offset-binary representation helpers. *)
  check "adjacent: width-one [2^32-1,2^32] has offset base 2^32-1"
    (match fwd_cert_adjacent_base a0 p32 with
     | Some a -> Num.eq_num a a0
     | None -> false);
  check "adjacent: offset binary z bounds 0..1"
    (match fwd_cert_offset_binary a0 p32 with
     | Some(a, zlo, zhi) ->
         Num.eq_num a a0 && Num.eq_num zlo fwd_zero &&
         Num.eq_num zhi fwd_one
     | None -> false);
  check "adjacent: valid offset accepted"
    (fwd_cert_offset_binary_valid a0 p32 a0);
  check "adjacent: invalid offset refused"
    (not (fwd_cert_offset_binary_valid a0 p32 (Num.add_num a0 fwd_one)));
  check "adjacent: wider range refused"
    (fwd_cert_adjacent_base a0 (Num.add_num p32 fwd_one) = None &&
     fwd_cert_offset_binary a0 (Num.add_num p32 fwd_one) = None);
  check "adjacent: singleton range refused"
    (fwd_cert_adjacent_base p32 p32 = None);
  check "adjacent: reversed range refused"
    (fwd_cert_adjacent_base p32 a0 = None);
  check "adjacent: offset residual shifts constant"
    (let (k, c) = fwd_cert_offset_residual (i 3, i 5) a0 in
     Num.eq_num k (i 3) &&
     Num.eq_num c (Num.add_num (i 5) (Num.mult_num (i 3) a0)));

  (* Exact interval closure and decide-outside on [2^32-1, 2^32]. *)
  let bnd = [(x, (Some a0, Some p32))] in
  check "adjacent: closure detects width-one range"
    (match fwd_cert_interval_adjacent [] bnd x with
     | Some a -> Num.eq_num a a0
     | None -> false);
  let (tag_adj, lo_adj, hi_adj) = fwd_cert_decide_atom [] bnd x in
  check "adjacent: range alone remains undecided (not binary)"
    (tag_adj = "uncertifiable" &&
     (match lo_adj with Some u -> Num.eq_num u a0 | None -> false) &&
     (match hi_adj with Some u -> Num.eq_num u p32 | None -> false));
  let row_hi = [([(x, fwd_one)], Num.minus_num p32)] in
  let (tag_hi, lo_hi, _) = fwd_cert_decide_atom row_hi bnd x in
  check "adjacent: pin high endpoint decides 2^32"
    (tag_hi = "decided" &&
     (match lo_hi with Some u -> Num.eq_num u p32 | None -> false));
  let row_lo = [([(x, fwd_one)], Num.minus_num a0)] in
  let (tag_lo, lo_lo, _) = fwd_cert_decide_atom row_lo bnd x in
  check "adjacent: pin low endpoint decides 2^32-1"
    (tag_lo = "decided" &&
     (match lo_lo with Some u -> Num.eq_num u a0 | None -> false));

  (* Split candidate selection and negative refusal cases. *)
  let lo_th = ASSUME (le (lit a0) x) in
  let hi_th = ASSUME (le x (lit p32)) in
  let info = fwd_cert_split_info (Some(a0, lo_th)) (Some(p32, hi_th)) in
  check "adjacent: split candidate carries offset base and bounds"
    (match info with
     | Some(base, lth, hth) ->
         Num.eq_num base a0 && aconv (concl lth) (concl lo_th) &&
         aconv (concl hth) (concl hi_th)
     | None -> false);
  let hi_wide = Num.add_num p32 fwd_one in
  let hi_th_wide = ASSUME (le x (lit hi_wide)) in
  check "adjacent: wider range is not a split candidate"
    (fwd_cert_split_info (Some(a0, lo_th)) (Some(hi_wide, hi_th_wide)) = None);
  check "adjacent: missing upper bound is not a split candidate"
    (fwd_cert_split_info (Some(a0, lo_th)) None = None);

  (* Kernel adjacent-case theorem: exact disjunction, bounded stamps,
     hypotheses drawn only from the bound assumptions. *)
  let disj_th = fwd_cert_adjacent_cases_thm x a0 lo_th hi_th in
  let expected = mk_disj (mk_eq(x, lit a0), mk_eq(x, lit p32)) in
  check "adjacent: kernel disjunction is x=a or x=a+1"
    (aconv (concl disj_th) expected);
  check "adjacent: kernel disjunction hypotheses from bounds"
    (List.for_all (fun h ->
       List.exists (aconv h) [concl lo_th; concl hi_th]) (hyp disj_th));
  check "adjacent: kernel disjunction stamps bounded"
    (List.for_all (fun s -> List.mem s [1;2;3]) (stamp_of disj_th));

  (* Bound-literal parsing used by prove_split. *)
  check "adjacent: bound literal parsing"
    (match fwd_cert_bound_lit 0 lo_th, fwd_cert_bound_lit 1 hi_th with
     | Some l, Some h -> Num.eq_num l a0 && Num.eq_num h p32
     | _ -> false);

  (* Candidate counting and split-limit refusal (mixed width-one atoms). *)
  let atoms5 = List.init 5 (fun k -> var (Printf.sprintf "adjlim%d" k)) in
  let all_adj _ = Some (a0, lo_th, hi_th) in
  let (cands5, over5) =
    fwd_split_candidates fwd_split_limit atoms5 all_adj in
  check "adjacent: split candidate limit counts adjacent atoms"
    (List.length cands5 = 5 && over5);
  let (cands4, over4) =
    fwd_split_candidates fwd_split_limit
      (List.filteri (fun k _ -> k < 4) atoms5) all_adj in
  check "adjacent: split candidate limit accepts up to 4"
    (List.length cands4 = 4 && not over4);
  let (cands_none, over_none) =
    fwd_split_candidates fwd_split_limit atoms5 (fun _ -> None) in
  check "adjacent: non-width-one atoms excluded from split candidates"
    (cands_none = [] && not over_none);
  check "split: fixed limit remains 4" (fwd_split_limit = 4)
;;

(* --- 10. Two-value offset rewrite, quotient/remainder columns and
       default refusal dumps (T11.136.1/.2). ------------------------ *)

let () =
  let one = fwd_one and zero = fwd_zero in
  let minus_one = Num.minus_num fwd_one in
  let p32 = Num.power_num (i 2) (i 32) in
  let a0 = Num.sub_num p32 fwd_one in
  let x = var "off_x" and y = var "off_y" and z = var "off_z" in

  (* Bounds-level two-value/offset classification, purely numeric. *)
  check "offset_bounds: 0..1 is two-value"
    (fwd_elim_two_value_bounds (Some(zero, TRUTH)) (Some(one, TRUTH)));
  check "offset_bounds: [2^32-1,2^32] is two-value"
    (fwd_elim_two_value_bounds (Some(a0, TRUTH)) (Some(p32, TRUTH)));
  check "offset_bounds: [2^32-1,2^32] offset base is low endpoint"
    (match fwd_elim_offset_base (Some(a0, TRUTH)) (Some(p32, TRUTH)) with
     | Some base -> Num.eq_num base a0
     | None -> false);
  check "offset_bounds: 0..1 offset base is zero"
    (match fwd_elim_offset_base (Some(zero, TRUTH)) (Some(one, TRUTH)) with
     | Some base -> Num.eq_num base zero
     | None -> false);
  check "offset_bounds: wider/singleton/missing bounds refused"
    (not (fwd_elim_two_value_bounds (Some(a0, TRUTH))
            (Some(Num.add_num p32 one, TRUTH))) &&
     not (fwd_elim_two_value_bounds (Some(p32, TRUTH)) (Some(p32, TRUTH))) &&
     not (fwd_elim_two_value_bounds (Some(a0, TRUTH)) None));

  (* Structural quotient/remainder column detection from a defining row. *)
  let s = var "qr_sum" and q = var "qr_quo" and r = var "qr_rem"
  and other = var "qr_other" and unrelated = var "qr_unrelated" in
  let row_of_form form =
    let lhs = bridge_lf_term (fst form, zero) in
    let rhs = bridge_int_lit (Num.minus_num (snd form)) in
    (ASSUME (mk_eq(lhs, rhs)), form) in
  let qr_row = row_of_form ([(s, one); (q, Num.minus_num p32); (r, minus_one)], zero) in
  let plain_row = row_of_form ([(other, one); (unrelated, one)], zero) in
  let nonzero_row = row_of_form ([(q, p32); (r, one)], one) in
  let bitval = mk_comb(bridge_int_of_num_tm,
      mk_comb(mk_const("bitval",[]), mk_var("qr_bit", `:bool`))) in
  let carry_row = row_of_form ([(s, one); (bitval, p32); (other, minus_one)], zero) in
  let qr_cols = fwd_elim_qr_column_atoms
      [qr_row; plain_row; nonzero_row; carry_row] in
  let in_cols a = List.exists (aconv a) qr_cols in
  check "qr_cols: quotient/remainder columns detected from defining row"
    (in_cols q && in_cols r);
  check "qr_cols: unrelated/bitval columns excluded"
    (not (in_cols unrelated) && not (in_cols bitval));
  check "qr_cols: nonzero-constant row ignored"
    (let only = fwd_elim_qr_column_atoms [nonzero_row] in
     not (List.exists (aconv q) only));
  check "qr_cols: power-of-two split bases recognized"
    (fwd_elim_is_pow2_gt1 (i 2) &&
     fwd_elim_is_pow2_gt1 p32 &&
     not (fwd_elim_is_pow2_gt1 one) &&
     not (fwd_elim_is_pow2_gt1 (i 3)));

  (* Quotient/remainder column enters general row elimination and cancels. *)
  let q_t = var "qr_target" and x_q = var "qr_x" in
  let qr_row2 = row_of_form ([(q_t, one); (x_q, one)], zero) in
  let qr_row3 = row_of_form ([(q_t, one); (x, one)], zero) in
  let qr_rows = [qr_row2; qr_row3] in
  let (qr_status, qr_new) = fwd_eliminate_binary_rows qr_rows [q_t] in
  check "qr_cols: elimination cancels quotient column"
    (qr_status = "added" && List.length qr_new = 1 &&
     (let (_, form) = List.hd qr_new in
      Num.eq_num (bridge_lf_coeff q_t (fst form)) zero));

  (* Offset-binary atom (bounds [a,a+1]) enters binary elimination and its
     two-value residual shift is exact; splitting only happens if the
     coefficient remains uncancelled. *)
  let o1 = row_of_form ([(x, one); (y, one)], zero) in
  let o2 = row_of_form ([(x, one); (z, one)], zero) in
  let (o_status, o_new) = fwd_eliminate_binary_rows [o1; o2] [x] in
  check "offset_bounds: adjacent atom eliminated as binary column"
    (o_status = "added" && List.length o_new = 1 &&
     (let (_, form) = List.hd o_new in
      Num.eq_num (bridge_lf_coeff x (fst form)) zero));
  check "offset: residual rewrite shifts constant by coefficient*base"
    (let (k, c) = fwd_cert_offset_residual (i 3, i 5) a0 in
     Num.eq_num k (i 3) &&
     Num.eq_num c (Num.add_num (i 5) (Num.mult_num (i 3) a0)));

  (* Default refusal-dump path selection, guard and bounded writer. *)
  check "dump: default path resolves when env unset or empty"
    (fwd_dump_resolve None = fwd_dump_default_path &&
     fwd_dump_resolve (Some "") = fwd_dump_default_path);
  check "dump: env override path is honored"
    (fwd_dump_resolve (Some "/tmp/override_dump.txt") =
       "/tmp/override_dump.txt");
  check "dump: default path passes guard"
    (fwd_dump_path_ok fwd_dump_default_path);
  check "dump: root path resolves unset/empty to no destination"
    (fwd_root_dump_resolve None = "" &&
     fwd_root_dump_resolve (Some "") = "");
  check "dump: root env override is honored"
    (fwd_root_dump_resolve (Some "/tmp/root_state_dump.txt") =
       "/tmp/root_state_dump.txt");
  check "dump: protected paths refused by guard"
    (not (fwd_dump_path_ok ".bench/ml_files/x.txt") &&
     not (fwd_dump_path_ok ".bench/s2n-bignum/arm/p384/proofs/x.txt") &&
     not (fwd_dump_path_ok ".bench/toplevel-thms/x.ml") &&
     not (fwd_dump_path_ok "research/axis-a/observations/x/answer.fed") &&
     not (fwd_dump_path_ok "research/sealed/reserve3/root_dump.txt") &&
     not (fwd_dump_path_ok "research/axis-a/proof-consultations.jsonl") &&
     not (fwd_dump_path_ok ".bench/t1111185/emission/answer.txt") &&
     not (fwd_dump_path_ok "tools/x.py"));
  let tmp_dump = Filename.temp_file "fwd_refusal_selftest" ".txt" in
  (try Sys.remove tmp_dump with _ -> ());
  fwd_dump_refusal_to tmp_dump ~atoms:[x; y]
    ~rows_acc:[o1] ~tbl:[] ~forced:[] ~bad:[x] ~split:[x]
    ~residual:([(x, one)], zero) ~tag:"selftest_refusal";
  let wrote_ok =
    Sys.file_exists tmp_dump &&
    (let ic = open_in_bin tmp_dump in
     let n = in_channel_length ic in
     let s = really_input_string ic n in
     close_in ic;
     n > 0 && n <= fwd_dump_max_bytes &&
     contains "tag=selftest_refusal" s &&
     contains "n_atoms=" s &&
     starts_with "n_atoms=" s) in
  check "dump: refusal writer writes bounded default-format file" wrote_ok;
  (try Sys.remove tmp_dump with _ -> ());
  let tmp_root = Filename.temp_file "fwd_root_selftest" ".txt" in
  (try Sys.remove tmp_root with _ -> ());
  let root_wrote =
    fwd_dump_write_to tmp_root ~atoms:[x; y]
      ~rows_acc:[o1] ~tbl:[] ~forced:[] ~bad:[x] ~split:[x]
      ~residual:([(x, one)], zero) ~tag:"root_state" in
  let root_ok =
    root_wrote && Sys.file_exists tmp_root &&
    (let ic = open_in_bin tmp_root in
     let n = in_channel_length ic in
     let s = really_input_string ic n in
     close_in ic;
     n > 0 && n <= fwd_dump_max_bytes &&
     contains "tag=root_state" s && starts_with "n_atoms=" s) in
  check "dump: root writer writes bounded root_state file" root_ok;
  (try Sys.remove tmp_root with _ -> ());
  check "dump: root writer refuses protected destination"
    (not (fwd_dump_write_to "research/sealed/root_state.txt" ~atoms:[x]
       ~rows_acc:[] ~tbl:[] ~forced:[] ~bad:[x] ~split:[x]
       ~residual:([(x, one)], zero) ~tag:"root_state"));
  (* T11.137.6/.8: branch case assumptions render deterministic case lines
     with explicit case=root|branch and case_conditions=<n> header tokens. *)
  let tmp_case = Filename.temp_file "fwd_case_selftest" ".txt" in
  (try Sys.remove tmp_case with _ -> ());
  fwd_dump_case_atoms := [(x, "1"); (y, "-3")];
  let case_wrote =
    fwd_dump_write_to tmp_case ~atoms:[x; y] ~rows_acc:[o1]
      ~tbl:[] ~forced:[] ~bad:[] ~split:[]
      ~residual:([(x, one)], zero) ~tag:"selftest_branch" in
  let case_ok =
    case_wrote && Sys.file_exists tmp_case &&
    (let ic = open_in_bin tmp_case in
     let n = in_channel_length ic in
     let s = really_input_string ic n in
     close_in ic;
     starts_with "n_atoms=" s &&
     contains "case=branch" s && contains "case_conditions=2" s &&
     contains "case 0 1" s && contains "case 1 -3" s) in
  check "dump: branch case assumptions emit case lines and header" case_ok;
  (try Sys.remove tmp_case with _ -> ());
  fwd_dump_case_atoms := [];
  let tmp_case_root = Filename.temp_file "fwd_case_root_selftest" ".txt" in
  (try Sys.remove tmp_case_root with _ -> ());
  let root_case_ok =
    fwd_dump_write_to tmp_case_root ~atoms:[x; y] ~rows_acc:[o1]
      ~tbl:[] ~forced:[] ~bad:[] ~split:[]
      ~residual:([(x, one)], zero) ~tag:"selftest_root" &&
    Sys.file_exists tmp_case_root &&
    (let ic = open_in_bin tmp_case_root in
     let n = in_channel_length ic in
     let s = really_input_string ic n in
     close_in ic;
     starts_with "n_atoms=" s &&
     contains "case=root" s && contains "case_conditions=0" s &&
     not (contains "case 0" s)) in
  check "dump: root case marker is explicit with zero conditions" root_case_ok;
  (try Sys.remove tmp_case_root with _ -> ());
  fwd_dump_case_atoms :=
    List.init (fwd_dump_max_case_atoms + 7) (fun _ -> (x, "1"));
  let tmp_case_cap = Filename.temp_file "fwd_case_cap_selftest" ".txt" in
  (try Sys.remove tmp_case_cap with _ -> ());
  let cap_ok =
    fwd_dump_write_to tmp_case_cap ~atoms:[x; y] ~rows_acc:[o1]
      ~tbl:[] ~forced:[] ~bad:[] ~split:[]
      ~residual:([(x, one)], zero) ~tag:"selftest_cap" &&
    Sys.file_exists tmp_case_cap &&
    (let ic = open_in_bin tmp_case_cap in
     let n = in_channel_length ic in
     let s = really_input_string ic n in
     close_in ic;
     contains
       (Printf.sprintf "case_conditions=%d" fwd_dump_max_case_atoms) s &&
     not (contains
       (Printf.sprintf "case_conditions=%d"
          (fwd_dump_max_case_atoms + 1)) s)) in
  check "dump: case condition count is bounded" cap_ok;
  fwd_dump_case_atoms := [];
  (try Sys.remove tmp_case_cap with _ -> ());
  let restore_cwd = Sys.getcwd () in
  let tmp_dir = Filename.temp_file "fwd_default_dir" "" in
  (try Sys.remove tmp_dir with _ -> ());
  (try Sys.mkdir tmp_dir 0o700 with _ -> ());
  let default_ok =
    try
      Sys.chdir tmp_dir;
      fwd_dump_refusal ~atoms:[x; y] ~rows_acc:[o1]
        ~tbl:[] ~forced:[] ~bad:[x] ~split:[x]
        ~residual:([(x, one)], zero) ~tag:"selftest_default";
      let p = fwd_dump_default_path in
      let ok = Sys.file_exists p &&
        (let ic = open_in_bin p in
         let n = in_channel_length ic in
         let s = really_input_string ic n in
         close_in ic;
         n > 0 && n <= fwd_dump_max_bytes &&
         contains "tag=selftest_default" s &&
         starts_with "n_atoms=" s) in
      Sys.chdir restore_cwd;
      ok
    with _ ->
      (try Sys.chdir restore_cwd with _ -> ());
      false in
  check "dump: default writer uses safe fallback and creates parent" default_ok;
  (try Sys.chdir restore_cwd with _ -> ());
  (try
     Sys.remove (Filename.concat tmp_dir fwd_dump_default_path)
   with _ -> ());
  (try Sys.rmdir (Filename.concat tmp_dir ".bench") with _ -> ());
  (try Sys.rmdir tmp_dir with _ -> ());
  let bad_path = "/tmp/fwd_refusal_selftest_should_not_exist/answer.txt" in
  (try Sys.remove bad_path with _ -> ());
  fwd_dump_refusal_to bad_path ~atoms:[x] ~rows_acc:[] ~tbl:[]
    ~forced:[] ~bad:[x] ~split:[x] ~residual:([(x, one)], zero)
    ~tag:"blocked";
  check "dump: protected destination is not written"
    (not (Sys.file_exists bad_path));
  check "dump: writer errors are swallowed"
    (let dir = Filename.dirname tmp_dump in
     let missing = Filename.concat dir
         "fwd_definitely_missing_parent_dir/dump.txt" in
     fwd_dump_refusal_to missing ~atoms:[x] ~rows_acc:[] ~tbl:[]
       ~forced:[] ~bad:[x] ~split:[x] ~residual:([(x, one)], zero)
       ~tag:"missing";
     not (Sys.file_exists missing));
  check "timeout: path resolves explicit and fallback destinations"
    (fwd_timeout_dump_resolve None (Some "/tmp/fb.txt") = "/tmp/fb.txt" &&
     fwd_timeout_dump_resolve (Some "") (Some "/tmp/fb.txt") = "/tmp/fb.txt" &&
     fwd_timeout_dump_resolve (Some "/tmp/t.txt") (Some "/tmp/fb.txt") =
       "/tmp/t.txt" &&
     fwd_timeout_dump_resolve None None = fwd_dump_default_path);
  check "timeout: interval parsing accepts positive finite values only"
    (fwd_timeout_interval_resolve None = None &&
     fwd_timeout_interval_resolve (Some "") = None &&
     fwd_timeout_interval_resolve (Some "0") = None &&
     fwd_timeout_interval_resolve (Some "-3") = None &&
     fwd_timeout_interval_resolve (Some "abc") = None &&
     fwd_timeout_interval_resolve (Some "1e9") = None &&
     (match fwd_timeout_interval_resolve (Some "2.5") with
      | Some v -> v = 2.5 | None -> false));
  check "timeout: phase parsing accepts positive integers only"
    (fwd_timeout_phases_resolve None = None &&
     fwd_timeout_phases_resolve (Some "") = None &&
     fwd_timeout_phases_resolve (Some "0") = None &&
     fwd_timeout_phases_resolve (Some "-2") = None &&
     fwd_timeout_phases_resolve (Some "x") = None &&
     fwd_timeout_phases_resolve (Some "3") = Some 3);
  check "timeout: due predicate fires on phase or elapsed interval"
    (not (fwd_timeout_due ~phase:1 ~interval:(Some 10.0)
            ~every_phases:(Some 3) ~elapsed:1.0) &&
     fwd_timeout_due ~phase:3 ~interval:(Some 10.0)
       ~every_phases:(Some 3) ~elapsed:1.0 &&
     fwd_timeout_due ~phase:1 ~interval:(Some 10.0)
       ~every_phases:None ~elapsed:10.5 &&
     not (fwd_timeout_due ~phase:0 ~interval:None
            ~every_phases:None ~elapsed:100.0));
  check "timeout: signal exit codes are explicit"
    (fwd_timeout_signal_code Sys.sigint = 130 &&
     fwd_timeout_signal_code Sys.sigterm = 143 &&
     fwd_timeout_signal_code Sys.sigalrm = 142 &&
     fwd_timeout_signal_code Sys.sigusr1 = 1);
  let tmp_timeout = Filename.temp_file "fwd_timeout_selftest" ".txt" in
  (try Sys.remove tmp_timeout with _ -> ());
  fwd_timeout_register (fun tag ->
      fwd_dump_write_to tmp_timeout ~atoms:[x; y]
        ~rows_acc:[o1] ~tbl:[] ~forced:[] ~bad:[x] ~split:[x]
        ~residual:([(x, one)], zero) ~tag);
  fwd_timeout_do_write "timeout_selftest";
  let timeout_ok =
    Sys.file_exists tmp_timeout &&
    (let ic = open_in_bin tmp_timeout in
     let n = in_channel_length ic in
     let s = really_input_string ic n in
     close_in ic;
     n > 0 && n <= fwd_dump_max_bytes &&
     contains "tag=timeout_selftest" s &&
     contains "n_atoms=" s && starts_with "n_atoms=" s) in
  check "timeout: registered state writer uses shared bounded format"
    timeout_ok;
  (try Sys.remove tmp_timeout with _ -> ());
  let bad_timeout = "/tmp/fwd_timeout_selftest/answer.txt" in
  (try Sys.remove bad_timeout with _ -> ());
  fwd_timeout_register (fun tag ->
      fwd_dump_write_to bad_timeout ~atoms:[x]
        ~rows_acc:[] ~tbl:[] ~forced:[] ~bad:[x] ~split:[x]
        ~residual:([(x, one)], zero) ~tag);
  fwd_timeout_do_write "timeout_blocked";
  check "timeout: protected destination is refused"
    (not (Sys.file_exists bad_timeout));
  fwd_timeout_clear ();
  fwd_timeout_do_write "timeout_cleared";
  check "timeout: cleared state writes nothing"
    (not (Sys.file_exists tmp_timeout))
;;

(* --- 11. Offline validation on saved branch-33 row/bound data
       (T11.136.1): sum_s160 offset binary and quotient/remainder
       columns from the saved dump/joint rows. ---------------------- *)

let () =
  let one = fwd_one and zero = fwd_zero in
  let minus_one = Num.minus_num fwd_one in
  let p32 = Num.power_num (i 2) (i 32) in
  let a0 = Num.sub_num p32 one in
  let b64 = Num.power_num (i 2) (i 64) in
  let v id = mk_var(Printf.sprintf "b33_%d" id, `:int`) in
  let row_of_form form =
    let lhs = bridge_lf_term (fst form, zero) in
    let rhs = bridge_int_lit (Num.minus_num (snd form)) in
    (ASSUME (mk_eq(lhs, rhs)), form) in
  let coeff_of a form = bridge_lf_coeff a (fst form) in
  let has_coeff a form = not (Num.eq_num (coeff_of a form) zero) in

  (* Saved branch-33 bounds for atom 159 &(val sum_s160) and rows 23/11. *)
  let v39 = v 39 and v150 = v 150 and v159 = v 159 and v243 = v 243
  and v51 = v 51 and v171 = v 171 and v169 = v 169 in
  let lo_th = ASSUME (le (lit a0) v159) in
  let hi_th = ASSUME (le v159 (lit p32)) in
  let tbl159 = [(v159, (Some(a0, lo_th), Some(p32, hi_th)))] in
  check "offline33: sum_s160 bounds [2^32-1,2^32] are two-value offset"
    (fwd_elim_two_value_bounds (Some(a0, lo_th)) (Some(p32, hi_th)) &&
     (match fwd_elim_offset_base (Some(a0, lo_th)) (Some(p32, hi_th)) with
      | Some base -> Num.eq_num base a0
      | None -> false) &&
     fwd_cert_offset_binary_valid a0 p32 a0 &&
     List.length (fwd_elim_binary_targets tbl159 [v159]) = 1);
  let row23 = row_of_form
      ([(v39, b64); (v159, one); (v150, minus_one); (v243, minus_one)], zero) in
  let row11 = row_of_form
      ([(v51, b64); (v171, one); (v159, minus_one); (v169, minus_one)], zero) in
  let (st_off, new_off) =
    fwd_eliminate_binary_rows [row23; row11] [v159] in
  check "offline33: saved rows eliminate sum_s160 binary column"
    (st_off = "added" && new_off <> [] &&
     List.for_all (fun (_, form) -> not (has_coeff v159 form)) new_off);
  let res_before = ([(v159, i 7)], i 11) in
  check "offline33: sum_s160 present in residual before reduction"
    (has_coeff v159 res_before);
  let res_after =
    fwd_unit_elim res_before (List.map snd (row23 :: row11 :: new_off)) [] in
  check "offline33: offset-binary elimination removes sum_s160 from residual"
    (not (has_coeff v159 res_after));
  let (ok, cshift) = fwd_cert_offset_residual (i 7, i 11) a0 in
  check "offline33: offset residual rewrite keeps b coefficient and shifts constant"
    (Num.eq_num ok (i 7) &&
     Num.eq_num cshift (Num.add_num (i 11) (Num.mult_num (i 7) a0)));

  (* Saved branch-33 quotient/remainder defining row for sum_s157 and mask
     relation (atoms 158, 1299, 1298, 243), plus actual quotient rows from
     dump rows 158/159/168/174 for columns 268/286/280. *)
  let v158 = v 158 and v1298 = v 1298 and v1299 = v 1299 in
  let qr_row = row_of_form
      ([(v158, one); (v1299, Num.minus_num p32); (v1298, minus_one)], zero) in
  let mask_row = row_of_form
      ([(v243, one); (v1298, minus_one)], zero) in
  let qr_cols = fwd_elim_qr_column_atoms [qr_row; mask_row] in
  let in_cols a = List.exists (aconv a) qr_cols in
  check "offline33: rem_32/quo_32(sum_s157) selected as quotient/remainder columns"
    (in_cols v1298 && in_cols v1299);
  let qr_bad = [v1298; v1299; v159] in
  let qr_targets = fwd_elim_qr_targets [qr_row; mask_row] qr_bad in
  check "offline33: residual rem/quo targets include both q and r only"
    (List.length qr_targets = 2 &&
     List.exists (aconv v1298) qr_targets &&
     List.exists (aconv v1299) qr_targets &&
     not (List.exists (aconv v159) qr_targets));

  (* Actual dump rows 158/159/168/174 with quotient columns 268/286/280. *)
  let v250 = v 250 and v256 = v 256 and v268 = v 268
  and v274 = v 274 and v262 = v 262 and v286 = v 286
  and v167 = v 167 and v280 = v 280 in
  let r158 = row_of_form
      ([(v250, one); (v268, Num.minus_num p32)], zero) in
  let r159 = row_of_form
      ([(v256, one); (v286, Num.minus_num p32); (v268, minus_one)], zero) in
  let r168 = row_of_form
      ([(v274, one); (v262, Num.minus_num p32); (v286, minus_one)], zero) in
  let r174 = row_of_form
      ([(v167, one); (v280, Num.minus_num p32); (v262, minus_one)], zero) in
  let dump_qr_rows = [r158; r159; r168; r174] in
  let actual_cols = fwd_elim_qr_column_atoms dump_qr_rows in
  check "offline33: dump quotient rows identify columns 268/286/280"
    (List.exists (aconv v268) actual_cols &&
     List.exists (aconv v286) actual_cols &&
     List.exists (aconv v280) actual_cols);
  let actual_targets = [v268; v286; v280] in
  let (st_qr, new_qr) =
    fwd_eliminate_binary_rows dump_qr_rows actual_targets in
  check "offline33: general elimination cancels dump quotient/remainder columns"
    (st_qr = "added" && new_qr <> [] &&
     List.for_all (fun (_, form) ->
         List.for_all (fun a -> not (has_coeff a form)) actual_targets) new_qr);
  let res_qr_before = ([(v268, i 5); (v286, i 5); (v280, i 5)], zero) in
  check "offline33: dump quotient/remainder columns present before reduction"
    (List.for_all (fun a -> has_coeff a res_qr_before) actual_targets);
  let res_qr_after =
    fwd_unit_elim res_qr_before
      (List.map snd (dump_qr_rows @ new_qr)) [] in
  let count_targets form =
    List.fold_left (fun n a -> if has_coeff a form then n + 1 else n) 0
      actual_targets in
  let n_before = count_targets res_qr_before
  and n_after = count_targets res_qr_after in
  Printf.printf
    "OFFLINE33 qr_terms_before=%d qr_terms_after=%d added_rows=%d\n%!"
    n_before n_after (List.length new_qr);
  check "offline33: elimination plus unit reduction reduces quotient/remainder terms"
    (n_before = 3 && n_after < n_before)
;;

(* --- 12. T11.127.1/.7: modular closure before splitting, carry-chain
       compression, limb-select resolution and exact binary products. ---- *)

let () =
  let one = fwd_one and zero = fwd_zero in
  let minus_one = Num.minus_num one in
  let row_of_form form =
    let lhs = bridge_lf_term (fst form, zero) in
    let rhs = bridge_int_lit (Num.minus_num (snd form)) in
    (ASSUME (mk_eq(lhs, rhs)), form) in
  let bit_atom name =
    mk_comb(bridge_int_of_num_tm,
      mk_comb(mk_const("bitval",[]), mk_var(name, `:bool`))) in

  (* Proved generic lemmas are kernel theorems with no hypotheses. *)
  check "t127 lemmas: select word/limb and binary product are theorems"
    (hyp FWD_SELECT_WORD_EQ = [] && hyp FWD_LIMB_SELECT_LEMMA = [] &&
     hyp FWD_BINARY_PRODUCT_LEMMA = [] &&
     is_forall (concl FWD_SELECT_WORD_EQ) &&
     is_forall (concl FWD_LIMB_SELECT_LEMMA) &&
     is_forall (concl FWD_BINARY_PRODUCT_LEMMA));
  check "t138 big-M implication lemmas are theorems"
    (hyp FWD_BIG_M_IMPL_ONE = [] && hyp FWD_BIG_M_IMPL_ZERO = [] &&
     is_forall (concl FWD_BIG_M_IMPL_ONE) &&
     is_forall (concl FWD_BIG_M_IMPL_ZERO) &&
     hyp FWD_BITVAL_INT_CASES = [] && hyp FWD_INT_VAL_COND_SELECT = [] &&
     hyp FWD_INT_DIFF_BOUNDS = [] && hyp FWD_BINARY_PRODUCT_SIGNED = []);
  (* Relevance classification: irrelevant / eliminable / dependent /
     necessary on a synthetic row graph, plus modulus-zero elimination. *)
  let gx = var "rel_gx" and hx = var "rel_hx" in
  let ccb = bit_atom "rel_cb" and ccc = bit_atom "rel_cc" in
  let ccf = bit_atom "rel_cf" and ccd = bit_atom "rel_cd" in
  let rel_rows = [
    row_of_form ([(gx, one); (hx, one)], zero);
    row_of_form ([(hx, one); (ccb, one)], zero);
    row_of_form ([(ccb, one); (ccc, one)], zero);
    row_of_form ([(gx, one); (ccf, one)], zero)] in
  let rel_res = ([(gx, one); (ccf, one); (ccb, one)], zero) in
  let rel_cls = fwd_condition_classify ~modulus:None ~goal_atoms:[gx]
      ~residual:rel_res ~fixed:[] ~rows:(List.map snd rel_rows)
      [ccb; ccc; ccf; ccd] in
  let cls_of a = snd (List.find (fun (b,_) -> aconv a b) rel_cls) in
  check "t138 relevance classes: irrelevant/eliminable/dependent/necessary"
    (cls_of ccd = "irrelevant" && cls_of ccc = "eliminable" &&
     cls_of ccb = "dependent" && cls_of ccf = "necessary");
  let rel_mod = fwd_condition_classify ~modulus:(Some (i 2))
      ~goal_atoms:[gx] ~residual:([(gx, one); (ccf, i 2)], zero)
      ~fixed:[] ~rows:[([(gx, one); (ccf, i 2)], zero)] [ccf] in
  check "t138 relevance: modulus-zero residual coefficient is eliminable"
    (match rel_mod with [(_, c)] -> c = "eliminable" | _ -> false);

  (* Exact modular reduction before any split: closed, outside span and
     fail-closed refusals. *)
  let mx = var "mod_x" and my = var "mod_y" and mz = var "mod_z" in
  let r1 = row_of_form ([(mx, one); (my, one)], zero) in
  let r2 = row_of_form ([(mx, one); (my, minus_one)], zero) in
  let res = ([(mx, i 2)], i 7) in
  let (tag, diff, nmult) = fwd_modular_reduce [r1; r2] res (i 7) [] in
  check "modular: exact span mod 7 closes with verified multipliers"
    (tag = "closed" && nmult > 0 &&
     List.length (fst diff) = 0 &&
     Num.eq_num (Num.mod_num (snd diff) (i 7)) zero);
  let res_bad = ([(mz, one)], zero) in
  let (tag_bad, diff_bad, n_bad) = fwd_modular_reduce [r1; r2] res_bad (i 7) [] in
  check "modular: atom outside row span returns reduced residual"
    (tag_bad = "reduced" && n_bad = 0 &&
     fwd_elim_form_eq diff_bad res_bad);
  let rfrac = row_of_form ([(mx, Num.div_num one (i 2))], zero) in
  let (tag_frac, _, _) = fwd_modular_reduce [rfrac] res (i 7) [] in
  check "modular: rational row coefficient refused fail-closed"
    (tag_frac = "refused_non_integer");
  let r_even = row_of_form ([(mx, i 2)], zero) in
  let (tag_ni, _, _) = fwd_modular_reduce [r_even] res (i 6) [] in
  check "modular: non-invertible pivot refused fail-closed"
    (tag_ni = "refused_not_invertible");
  let (tag_mod, _, _) = fwd_modular_reduce [r1] res zero [] in
  check "modular: nonpositive modulus refused fail-closed"
    (tag_mod = "refused_modulus");
  let (tag_empty, _, _) = fwd_modular_reduce [] res (i 7) [] in
  check "modular: empty row system is not in span"
    (tag_empty = "not_in_span");
  (* Widest-first pivot selection: with a wide and narrow atom in one row and
     residual wide - narrow, the pivot falls on the wide atom, so the reduced
     residual is supported on the narrow atom. *)
  let wide = var "mod_wide" and narrow = var "mod_narrow" in
  let r_wn = row_of_form ([(narrow, one); (wide, one)], zero) in
  let res_wn = ([(wide, one); (narrow, minus_one)], zero) in
  let tbl_wf =
    [(wide, (Some(zero, TRUTH), Some(i 10, TRUTH)));
     (narrow, (Some(zero, TRUTH), Some(one, TRUTH)))] in
  let (tag_wf, diff_wf, n_wf) =
    fwd_modular_reduce [r_wn] res_wn (i 7) tbl_wf in
  check "modular: widest-first pivot returns reduced residual on narrow atom"
    (tag_wf = "reduced" && n_wf = 1 &&
     Num.eq_num (bridge_lf_coeff narrow (fst diff_wf))
       (Num.minus_num (i 2)) &&
     Num.eq_num (bridge_lf_coeff wide (fst diff_wf)) zero);
  (* Parity-aware equivalence/complement classes: x + y = 1 and x = z
     collapse y and z onto the canonical representative x with verified
     kernel relation replay; residual 2y + 3z becomes x + 2. *)
  let px = var "par_x" and py = var "par_y" and pz = var "par_z" in
  let pr1 = row_of_form ([(px, one); (py, one)], minus_one) in
  let pr2 = row_of_form ([(px, one); (pz, minus_one)], zero) in
  let ptbl =
    [(px, (Some(zero, TRUTH), Some(one, TRUTH)));
     (py, (Some(zero, TRUTH), Some(one, TRUTH)));
     (pz, (Some(zero, TRUTH), Some(one, TRUTH)))] in
  let pres = ([(py, i 2); (pz, i 3)], zero) in
  let (pout, ncls, nsub) = fwd_parity_reduce [pr1; pr2] ptbl pres in
  check "parity: equivalence/complement classes canonicalise residual"
    (ncls = 1 && nsub = 2 &&
     fwd_elim_form_eq pout ([(px, one)], i 2));

  (* Generic carry-chain compression on add/sub fixtures of length 2..9, with
     and without a final select row: one telescope row, internal carries
     cancelled, theorem replayed from source hypotheses only. *)
  let b64 = Num.power_num (i 2) (i 64) in
  let make_chain kind n with_select =
    let tag = Printf.sprintf "c127_%s_%d_%s" kind n
        (if with_select then "sel" else "nosel") in
    let carries = List.init (n + 1) (fun k ->
        bit_atom (Printf.sprintf "%s_c%d" tag k)) in
    let xs = List.init n (fun k -> var (Printf.sprintf "%s_x%d" tag k)) in
    let ys = List.init n (fun k -> var (Printf.sprintf "%s_y%d" tag k)) in
    let rows = List.init n (fun idx ->
        let c_in = List.nth carries idx in
        let c_out = List.nth carries (idx + 1) in
        let x = List.nth xs idx and y = List.nth ys idx in
        let form = if kind = "add" then
            ([(c_out, b64); (x, one); (y, minus_one); (c_in, minus_one)],
             zero)
          else
            ([(x, one); (c_in, one); (y, minus_one);
              (c_out, Num.minus_num b64)], zero) in
        row_of_form form) in
    let rows = if with_select then begin
        let c_n = List.nth carries n in
        let sel = bit_atom (Printf.sprintf "%s_sel" tag) in
        rows @ [row_of_form ([(c_n, one); (sel, one)], minus_one)]
      end else rows in
    (rows, carries) in
  List.iter (fun kind ->
      List.iter (fun with_select ->
          for n = 2 to 9 do
            let (rows, carries) = make_chain kind n with_select in
            let (added, infos) = fwd_compress_carry_chains rows in
            let label = Printf.sprintf "chain127: %s n=%d %s" kind n
                (if with_select then "sel" else "nosel") in
            let ok = match added, infos with
              | [(th, form)], [(len, first_in, terminal, internals)] ->
                  let internal = List.filteri (fun idx _ ->
                      idx > 0 && idx < n) carries in
                  len = n &&
                  (match first_in with
                   | Some a -> aconv a (List.nth carries 0)
                   | None -> false) &&
                  aconv terminal (List.nth carries n) &&
                  List.length internals = n - 1 &&
                  List.for_all (fun a ->
                      List.exists (aconv a) internal) internals &&
                  List.for_all (fun a ->
                      Num.eq_num (bridge_lf_coeff a (fst form)) zero) internals &&
                  (match fwd_elim_row_form th with
                   | Some f -> fwd_elim_form_eq f form
                   | None -> false) &&
                  List.for_all (fun h ->
                      List.exists (fun (rth, _) -> aconv h (concl rth)) rows)
                    (hyp th)
              | _ -> false in
            check (label ^ " compresses to one replayed telescope") ok
          done)
        [false; true])
    ["add"; "sub"];
  let (rows1, _) = make_chain "add" 1 false in
  let (added1, infos1) = fwd_compress_carry_chains rows1 in
  check "chain127: single-row chain adds no telescope row"
    (added1 = [] && List.length infos1 = 1 &&
     (match infos1 with [(1, _, _, [])] -> true | _ -> false));
  let dup_c = bit_atom "dup_c1" in
  let dup_rows = [
    row_of_form ([(dup_c, b64); (var "dup_a", one)], zero);
    row_of_form ([(dup_c, b64); (var "dup_b", one)], zero);
  ] in
  let (added_dup, infos_dup) = fwd_compress_carry_chains dup_rows in
  check "chain127: ambiguous carry producer refused fail-closed"
    (added_dup = [] && infos_dup = []);

  (* Limb-select resolution through the proved select lemma: flag forced to 1
     selects the first list, flag forced to 0 selects the second. *)
  let sel_word_tm =
    `word_or (word_and (s127_x:int64) (word_neg (word (bitval s127_b))))
             (word_and (s127_d:int64) (word_not (word_neg (word (bitval s127_b)))))` in
  let tyv = List.hd (tyvars (get_const_type "val")) in
  let val_const = mk_const("val", [bridge_finty 64, tyv]) in
  let sel_atom = mk_comb(bridge_int_of_num_tm,
      mk_comb(val_const, sel_word_tm)) in
  let bvar = mk_var("s127_b", `:bool`) in
  let flag_atom = mk_comb(bridge_int_of_num_tm,
      mk_comb(mk_const("bitval",[]), bvar)) in
  let x_atom = mk_comb(bridge_int_of_num_tm,
      mk_comb(val_const, mk_var("s127_x", `:int64`))) in
  let d_atom = mk_comb(bridge_int_of_num_tm,
      mk_comb(val_const, mk_var("s127_d", `:int64`))) in
  let check_select v chosen rejected =
    let flag_form = if Num.eq_num v one then ([(flag_atom, one)], minus_one)
      else ([(flag_atom, one)], zero) in
    let flag_row = row_of_form flag_form in
    let (out_rows, flags) = fwd_select_resolve_rows [flag_row] [sel_atom] in
    match out_rows with
    | [(th, form)] ->
        List.exists (aconv flag_atom) flags &&
        Num.eq_num (bridge_lf_coeff sel_atom (fst form)) one &&
        Num.eq_num (bridge_lf_coeff chosen (fst form))
          (Num.minus_num one) &&
        Num.eq_num (bridge_lf_coeff rejected (fst form)) zero &&
        (match fwd_elim_row_form th with
         | Some f -> fwd_elim_form_eq f form
         | None -> false) &&
        List.for_all (fun h -> aconv h (concl (fst flag_row))) (hyp th)
    | _ -> false in
  check "select127: forced flag 1 resolves select to first limb"
    (check_select one x_atom d_atom);
  check "select127: forced flag 0 resolves select to second limb"
    (check_select zero d_atom x_atom);
  let conflicting = [row_of_form ([(flag_atom, one)], zero);
                     row_of_form ([(flag_atom, one)], minus_one)] in
  check "select127: conflicting flag forces refuse resolution"
    (let (out_rows, _) = fwd_select_resolve_rows conflicting [sel_atom] in
     out_rows = []);
  check "select127: unforced flag yields no derived select row"
    (let (out_rows, _) = fwd_select_resolve_rows [] [sel_atom] in
     out_rows = []);
  let sel_word_sub_tm =
    `word_or (word_and (s127_x:int64) (word_sub (word 0) (word (bitval s127_b))))
             (word_and (s127_d:int64)
                       (word_not (word_sub (word 0) (word (bitval s127_b)))))` in
  let sel_atom_sub = mk_comb(bridge_int_of_num_tm,
      mk_comb(val_const, sel_word_sub_tm)) in
  let flag_row_one = row_of_form ([(flag_atom, one)], minus_one) in
  check "select127: word_sub mask form and swapped operands recognised"
    (match fwd_select_resolve_rows [flag_row_one] [sel_atom_sub] with
     | ([(_, form)], _) ->
         Num.eq_num (bridge_lf_coeff sel_atom_sub (fst form)) one &&
         Num.eq_num (bridge_lf_coeff x_atom (fst form)) (Num.minus_num one) &&
         Num.eq_num (bridge_lf_coeff d_atom (fst form)) zero
     | _ -> false)
;;

(* --- cached implications and combinations preserve premise dependencies. *)
let () =
  let x = var "mcx" and y = var "mcy" in
  let g = le x y in
  let h = ASSUME g in
  let imp1 = fwd_prove_imps "memo_imp" [h] g in
  let imp2 = fwd_prove_imps "memo_imp" [h] g in
  check "memo: cached implication is hyp-free and reusable"
    (hyp imp2 = [] && aconv (concl imp1) (concl imp2));
  let applied = MP imp2 h in
  check "memo: applied cached implication keeps current hypotheses"
    (aconv (concl applied) g &&
     List.for_all (fun hp -> aconv hp (concl h)) (hyp applied));
  let eq1 = eq x (lit (i 1)) and eq2 = eq y (lit (i 2)) in
  let form1 =
    match fwd_elim_row_form (ASSUME eq1) with
    | Some f -> f | None -> failwith "memo form1" in
  let form2 =
    match fwd_elim_row_form (ASSUME eq2) with
    | Some f -> f | None -> failwith "memo form2" in
  let rows_a = [(ASSUME eq1, form1); (ASSUME eq2, form2)] in
  let w = [(0, i 1); (1, i 1)] in
  let th_a = fwd_elim_combine_cached rows_a w in
  check "memo: combination theorem has source hypotheses"
    (List.for_all (fun hp -> aconv hp eq1 || aconv hp eq2) (hyp th_a));
  let extra1 = le (var "me1") (lit (i 0)) in
  let extra2 = le (var "me2") (lit (i 0)) in
  let imp1_tm = mk_imp(extra1, eq1) and imp2_tm = mk_imp(extra2, eq2) in
  let th_b1 = MP (ASSUME imp1_tm) (ASSUME extra1) in
  let th_b2 = MP (ASSUME imp2_tm) (ASSUME extra2) in
  let rows_b = [(th_b1, form1); (th_b2, form2)] in
  let th_b = fwd_elim_combine_cached rows_b w in
  let allowed = [extra1; extra2; imp1_tm; imp2_tm] in
  check "memo: cached combination re-applies current premises only"
    (aconv (concl th_b) (concl th_a) &&
     List.for_all (fun hp -> List.exists (aconv hp) allowed) (hyp th_b) &&
     not (List.exists (aconv eq1) (hyp th_b)) &&
     not (List.exists (aconv eq2) (hyp th_b)));
  let raw = fwd_elim_combine_theorems rows_a w in
  check "memo: cached combination matches direct combination"
    (aconv (concl raw) (concl th_a))
;;

(* --- T11.138 generic meaning-based mask inference (kernel-checked). --- *)
let () =
  check "mask_sem: FWD_VAL_WORD_MASK closed"
    (hyp FWD_VAL_WORD_MASK = [] &&
     List.for_all (fun s -> List.mem s [1;2;3]) (stamp_of FWD_VAL_WORD_MASK));
  check "mask_sem: FWD_INT_SMALL2_CASES closed"
    (hyp FWD_INT_SMALL2_CASES = [] &&
     List.for_all (fun s -> List.mem s [1;2;3]) (stamp_of FWD_INT_SMALL2_CASES));
  let b64 = fwd_pow2 64 in
  let bm1 = Num.sub_num b64 fwd_one in
  let i n = Num.num_of_int n in
  let one = fwd_one and minus_one = Num.minus_num fwd_one in
  let bit_atom name =
    mk_comb(bridge_int_of_num_tm,
      mk_comb(mk_const("bitval",[]), mk_var(name, `:bool`))) in
  let row_of_form form =
    let lhs = bridge_lf_term (fst form, fwd_zero) in
    let rhs = bridge_int_lit (Num.minus_num (snd form)) in
    let tm = mk_eq(lhs, rhs) in
    (ASSUME tm, form, tm) in
  let assume_bound a v side =
    let goal = if side = 0 then BRIDGE_INT_LE (bridge_int_lit v) a
               else BRIDGE_INT_LE a (bridge_int_lit v) in
    ASSUME goal in
  let set_bound tbl a lo hi =
    let lo_th = assume_bound a lo 0 in
    let hi_th = assume_bound a hi 1 in
    fwd_pair_tbl_set tbl a ((Some(lo,lo_th)),(Some(hi,hi_th))) in
  let tyw = `:int64` in
  let w = mk_var("mw", tyw) in
  let va = fwd_mask_val_atom 64 w in
  let bc1 = mk_var("mc1", `:bool`) in
  let bc2 = mk_var("mc2", `:bool`) in
  let c1 = mk_comb(bridge_int_of_num_tm, mk_comb(mk_const("bitval",[]), bc1)) in
  let c2 = mk_comb(bridge_int_of_num_tm, mk_comb(mk_const("bitval",[]), bc2)) in
  let K = i 4294967295 in
  let word_c = mk_const("word",[bridge_finty 64, `:N`]) in
  let and_c = mk_const("word_and",[bridge_finty 64, `:N`]) in
  let wand = mk_comb(mk_comb(and_c, mk_comb(word_c, mk_numeral K)), w) in
  let aK = fwd_mask_val_atom 64 wand in
  (* Binary small-atom case: -B*c1 + va + c2 = 0 with c2 in 0..1. *)
  let row_form = ([(c1, Num.minus_num b64); (va, one); (c2, one)], i 0) in
  let (row_th, row_form', row_tm) = row_of_form row_form in
  let rows = [(row_th, row_form')] in
  let tbl = [] in
  let tbl = set_bound tbl va (i 0) bm1 in
  let tbl = set_bound tbl c1 (i 0) (i 1) in
  let tbl = set_bound tbl c2 (i 0) (i 1) in
  let derived = fwd_mask_infer_rows ~max_derived:8 rows tbl [aK] in
  check "mask_sem: binary row derives value and word_and rows"
    (List.length derived = 2);
  let has_form pred = List.exists (fun (_,form) -> pred form) derived in
  check "mask_sem: value row va = (B-1)*c1"
    (has_form (fun (xs,c) ->
       Num.eq_num c fwd_zero &&
       Num.eq_num (bridge_lf_coeff va xs) one &&
       Num.eq_num (bridge_lf_coeff c1 xs) (Num.minus_num bm1) &&
       Num.eq_num (bridge_lf_coeff c2 xs) fwd_zero));
  check "mask_sem: word_and row aK = K*c1"
    (has_form (fun (xs,c) ->
       Num.eq_num c fwd_zero &&
       Num.eq_num (bridge_lf_coeff aK xs) one &&
       Num.eq_num (bridge_lf_coeff c1 xs) (Num.minus_num K) &&
       Num.eq_num (bridge_lf_coeff va xs) fwd_zero));
  check "mask_sem: derived row hypotheses from source premises"
    (List.for_all (fun (th,_) ->
       List.for_all (fun h -> aconv h row_tm ||
         (match h with
          | Comb(Comb(Const("int_le",_),_),_) ->
              List.exists (fun a ->
                aconv (lhand h) a || aconv (rand h) a) [va;c1;c2]
          | _ -> false)) (hyp th)) derived);
  (* Ternary small-atom case: -B*c1 + va + s = 0 and s - c1 = 0 with s in 0..2. *)
  let s = mk_var("ms", `:int`) in
  let row_form2 = ([(c1, Num.minus_num b64); (va, one); (s, one)], i 0) in
  let row_form2b = ([(s, one); (c1, minus_one)], i 0) in
  let (r2, f2, _) = row_of_form row_form2 in
  let (r2b, f2b, _) = row_of_form row_form2b in
  let rows2 = [(r2, f2); (r2b, f2b)] in
  let tbl2 = [] in
  let tbl2 = set_bound tbl2 va (i 0) bm1 in
  let tbl2 = set_bound tbl2 c1 (i 0) (i 1) in
  let tbl2 = set_bound tbl2 s (i 0) (i 2) in
  let derived2 = fwd_mask_infer_rows ~max_derived:8 rows2 tbl2 [aK] in
  check "mask_sem: ternary 0..2 row derives both rows"
    (List.length derived2 = 2 &&
     List.exists (fun (_,form) ->
       Num.eq_num (bridge_lf_coeff va (fst form)) one &&
       Num.eq_num (bridge_lf_coeff c1 (fst form)) (Num.minus_num bm1)) derived2 &&
     List.exists (fun (_,form) ->
       Num.eq_num (bridge_lf_coeff aK (fst form)) one &&
       Num.eq_num (bridge_lf_coeff c1 (fst form)) (Num.minus_num K)) derived2);
  check "mask_sem: split limit unchanged" (fwd_split_limit = 4)
;;

(* --- T11.138 word-congruence and negation-mask lemmas (kernel-checked). --- *)
let () =
  let closed th = hyp th = [] && List.for_all (fun s -> List.mem s [1;2;3]) (stamp_of th) in
  check "word_cong: peel lemmas closed"
    (closed FWD_INT_PEEL_HI && closed FWD_INT_PEEL_LO);
  check "word_cong: congruence and nonzero-product lemmas closed"
    (closed FWD_INT_CONG_EQ_DIFF && closed FWD_INT_MUL_NZ_ZERO &&
     closed FWD_INT_ZERO_NE_ONE);
  check "word_cong: 2^64 absolute bound closed" (closed FWD_INT_ABS_LT_B);
  check "word_cong: double-negation bitval value closed"
    (closed FWD_VAL_WORD_NEG_NEG_BITVAL);
  check "word_cong: binary word_and-neg masks closed"
    (closed FWD_VAL_WORD_AND_NEG_BINARY &&
     closed FWD_VAL_WORD_AND_NEG_BINARY_SYM)
;;

Printf.printf "BRIDGE_FWD_CERT_OK checks=%d failures=%d\n%!" !checks !failures;;
if !failures <> 0 then exit 1;;
