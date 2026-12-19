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

  (* unsupported non-linear goal shape wrapped as guard *)
  let ngoal = le (mk_binop bridge_int_mul_tm a b) (lit (i 0)) in
  ignore (expect_failure "cert: non-linear goal wrapped as GUARD"
    (fun s -> starts_with "FWD_ARITH_GUARD" s)
    (fun () -> fwd_prove_imps "shape" badths ngoal));
;;

Printf.printf "BRIDGE_FWD_CERT_OK checks=%d failures=%d\n%!" !checks !failures;;
if !failures <> 0 then exit 1;;
