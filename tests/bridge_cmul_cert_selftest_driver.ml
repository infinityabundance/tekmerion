(* Driver for tests/bridge_cmul_cert_selftest.sh.
 *
 * The shell script prepends tests/bridge_cmul_cert_shim.ml and the block
 * between BEGIN/END CMR_CERT_STANDALONE in tools/bridge_cmul.ml, so every
 * assertion below runs the shipped CMUL guard and bounded explicit linear
 * certificate construction inside the real HOL Light kernel.
 *
 * Checks:
 *   - the structural guard refuses general INT_ARITH_TAC above the threshold
 *     with the CMR_ARITH_GUARD diagnostic and still accepts a small closure;
 *   - above the threshold the certificate proves linear integer goals over
 *     multiple parameterizations (equal/strict goals, equalities, large
 *     constants, denominators, many variables) with exact Num arithmetic;
 *   - every returned implication theorem has no hypotheses, its conclusion is
 *     exactly the stacked implication, and its axiom stamps stay in the
 *     kernel/definition/axiom range [1;2;3];
 *   - modus ponens on the assumptions yields the goal with hypotheses drawn
 *     only from the assumption terms;
 *   - integer rounding (Chvatal-Gomory cuts) closes goals that are false over
 *     the rationals but true over the integers;
 *   - a contradiction goal `F` is proved from a large inconsistent closure;
 *   - a valid but unprovable goal (including `F` from a satisfiable closure)
 *     fails closed with CMR_CERT_NOMATCH, never a proof-of-FALSE shortcut and
 *     never a fallback to general INT_ARITH_TAC;
 *   - an unsupported non-linear goal shape is wrapped as CMR_ARITH_GUARD.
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
let ff = `F`;;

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

(* --- 1. Guard threshold -------------------------------------------- *)

let () =
  check "guard: limit is 8" (cmr_int_arith_guard_limit = 8);

  let a = var "ga" and b = var "gb" in
  let small = List.init 8 (fun k -> ASSUME (le (var (Printf.sprintf "gs%d" k)) a)) in
  let ths_small = ASSUME (le a b) :: List.tl small in
  let th_small = cmr_guarded_int_arith "small_test" ths_small (le a b) in
  check "guard: 8 assumptions allowed"
    (hyp th_small = [] &&
     aconv (concl th_small) (bridge_mk_imps ths_small (le a b)));

  let junk9 =
    List.init 9 (fun k -> ASSUME (le (var (Printf.sprintf "gj%d" k)) a)) in
  let msg = expect_failure "guard: 9 assumptions refused"
      (fun s -> starts_with "CMR_ARITH_GUARD" s && contains "limit 8" s)
      (fun () -> cmr_guarded_int_arith "guard_test" junk9 (le a a)) in
  check "guard: diagnostic names label/count/limit"
    (contains "guard_test" msg &&
     contains "9 assumptions" msg &&
     contains "limit 8" msg)
;;

(* --- 2. Certificate path and semantics ----------------------------- *)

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
  let h_two = ASSUME (le (mk_binop bridge_int_mul_tm (lit (Num.num_of_int 2)) a) (lit cmr_zero)) in
  let ths9 = h_two :: junk 8 "d" in
  let goal9 = le a (lit cmr_zero) in
  check_cert "cert: <= (9 hyps)"
    ths9 goal9 (cmr_prove_imps "cert_le" ths9 goal9);

  (* 0 <= a and a <= 0 imply a = 0 with 9 assumptions *)
  let h1 = ASSUME (le (lit cmr_zero) a) in
  let h2 = ASSUME (le a (lit cmr_zero)) in
  let ths9eq = h1 :: h2 :: junk 7 "e" in
  check_cert "cert: equality antisym (9 hyps)"
    ths9eq (eq a (lit cmr_zero))
    (cmr_prove_imps "antisym" ths9eq (eq a (lit cmr_zero)));

  (* strict goal with 10 assumptions *)
  let h3 = ASSUME (lt a b) and h4 = ASSUME (le b c) in
  let ths10 = h3 :: h4 :: junk 8 "s" in
  check_cert "cert: strict transitive (10 hyps)"
    ths10 (lt a c) (cmr_prove_imps "strict" ths10 (lt a c));

  (* large constants (2^64) with 11 assumptions *)
  let big = Num.power_num (Num.num_of_int 2) (Num.num_of_int 64) in
  let hb1 = ASSUME (le a (lit big)) and hb2 = ASSUME (le (lit big) a) in
  let ths11 = hb1 :: hb2 :: junk 9 "b" in
  check_cert "cert: large constant equality (11 hyps)"
    ths11 (eq a (lit big))
    (cmr_prove_imps "big_eq" ths11 (eq a (lit big)));

  (* equality hypotheses with 12 assumptions *)
  let h5 = ASSUME (eq a b) and h6 = ASSUME (eq b c) in
  let ths12 = h5 :: h6 :: junk 10 "q" in
  check_cert "cert: equality chain (12 hyps)"
    ths12 (eq a c) (cmr_prove_imps "eq_chain" ths12 (eq a c));

  (* many variables: x0 <= x1 <= ... <= x9 with 20 assumptions *)
  let xs = List.init 11 (fun k -> var (Printf.sprintf "x%d" k)) in
  let chain =
    List.init 10 (fun k -> ASSUME (le (List.nth xs k) (List.nth xs (k + 1)))) in
  let junk20 = List.init 10 (fun k -> ASSUME (le (lit cmr_zero) (List.nth xs k))) in
  let ths20 = chain @ junk20 in
  check_cert "cert: 20 hyps across 11 variables"
    ths20 (le (List.nth xs 0) (List.nth xs 10))
    (cmr_prove_imps "chain20" ths20 (le (List.nth xs 0) (List.nth xs 10)));

  (* 9 assumptions, valid goal not implied: must fail closed, no Int_arith fallback *)
  let hz = ASSUME (le a (lit cmr_zero)) in
  let badths = hz :: junk 8 "n" in
  let badgoal = le (lit cmr_one) a in
  ignore (expect_failure "cert: unprovable goal refused as NOMATCH"
    (fun s -> starts_with "CMR_CERT_NOMATCH" s)
    (fun () -> cmr_prove_imps "bad" badths badgoal));
  ignore (expect_failure "cert: repeated unprovable goal refused as NOMATCH"
    (fun s -> starts_with "CMR_CERT_NOMATCH" s)
    (fun () -> cmr_prove_imps "bad2" badths badgoal));

  (* unsupported non-linear goal shape wrapped as guard *)
  let ngoal = le (mk_binop bridge_int_mul_tm a b) (lit cmr_zero) in
  ignore (expect_failure "cert: non-linear goal wrapped as GUARD"
    (fun s -> starts_with "CMR_ARITH_GUARD" s)
    (fun () -> cmr_prove_imps "shape" badths ngoal));

  (* --- 3. Integer rounding inside the bounded certificate ----------- *)

  let two_a = mk_binop bridge_int_mul_tm (lit (Num.num_of_int 2)) a in

  (* 2*x <= 1 over integers forces x <= 0 (rational LP allows 1/2). *)
  let h_round = ASSUME (le two_a (lit cmr_one)) in
  let h_nonneg = ASSUME (le (lit cmr_zero) a) in
  let ths_round = h_round :: h_nonneg :: junk 7 "r" in
  check_cert "round: 2*x<=1 & 0<=x gives x=0 (9 hyps)"
    ths_round (eq a (lit cmr_zero))
    (cmr_prove_imps "round_eq" ths_round (eq a (lit cmr_zero)));

  (* 2*x <= 3 rounds to x <= 1. *)
  let h_round3 = ASSUME (le two_a (lit (Num.num_of_int 3))) in
  let ths_round3 = h_round3 :: junk 8 "s" in
  check_cert "round: 2*x<=3 gives x<=1 (9 hyps)"
    ths_round3 (le a (lit cmr_one))
    (cmr_prove_imps "round_le" ths_round3 (le a (lit cmr_one)));

  (* Negative floor: 2*x <= -1 rounds to x <= -1. *)
  let h_roundneg = ASSUME (le two_a (lit (Num.minus_num cmr_one))) in
  let ths_roundneg = h_roundneg :: junk 8 "n" in
  check_cert "round: 2*x<=-1 gives x<=-1 (9 hyps)"
    ths_roundneg (le a (lit (Num.minus_num cmr_one)))
    (cmr_prove_imps "round_neg" ths_roundneg
      (le a (lit (Num.minus_num cmr_one))));

  (* Equality integrality: 2*x = 1 is inconsistent over integers. *)
  let h_eq2 = ASSUME (eq two_a (lit cmr_one)) in
  let ths_eq2 = h_eq2 :: junk 8 "e" in
  check_cert "round: 2*x=1 equality contradiction (9 hyps)"
    ths_eq2 (le a (lit cmr_zero))
    (cmr_prove_imps "round_eq_contra" ths_eq2 (le a (lit cmr_zero)));

  (* Integrality-forced quotient atom: 3*x = y, 0<=y<=1, 0<=x -> x=0. *)
  let three_a = mk_binop bridge_int_mul_tm (lit (Num.num_of_int 3)) a in
  let h_q1 = ASSUME (eq three_a b) in
  let h_q2 = ASSUME (le (lit cmr_zero) b) in
  let h_q3 = ASSUME (le b (lit cmr_one)) in
  let h_q4 = ASSUME (le (lit cmr_zero) a) in
  let ths_q = h_q1 :: h_q2 :: h_q3 :: h_q4 :: junk 5 "q" in
  check_cert "round: 3*x=y & 0<=y<=1 gives x=0 (9 hyps)"
    ths_q (eq a (lit cmr_zero))
    (cmr_prove_imps "quotient_atom" ths_q (eq a (lit cmr_zero)));

  (* --- 4. Contradiction goal `F` ------------------------------------ *)

  let hz0 = ASSUME (le a (lit cmr_zero)) in
  let hz1 = ASSUME (le (lit cmr_one) a) in
  let contra_ths = hz0 :: hz1 :: junk 8 "c" in
  check_cert "F: inconsistent closure proves F (10 hyps)"
    contra_ths ff (cmr_prove_imps "contra_F" contra_ths ff);

  (* Satisfiable closure must not prove F (no proof-of-FALSE shortcut). *)
  let safe_ths = List.init 10 (fun k ->
      ASSUME (le (lit cmr_zero) (var (Printf.sprintf "v%d" k)))) in
  ignore (expect_failure "F: satisfiable closure refuses F"
    (fun s -> starts_with "CMR_CERT_NOMATCH" s)
    (fun () -> cmr_prove_imps "no_false" safe_ths ff))
;;

(* --- 5. T11.139.29 direct certificate callsites -------------------- *)

let () =
  let a = var "fe_a" and v = lit (Num.num_of_int 5) in
  let lth = ASSUME (le v a) and hth = ASSUME (le a v) in
  check_cert "direct: forced equality from lo/hi (2 hyps)"
    [lth; hth] (eq a v)
    (cmr_linear_cert_prove [lth; hth] (eq a v));

  let b = var "lb_b" and c = var "lb_c" in
  let comb = ASSUME (eq (mk_binop bridge_int_add_tm a b) c) in
  let goal = eq (mk_binop bridge_int_add_tm b a) c in
  check_cert "direct: linear bridge to goal (1 hyp)"
    [comb] goal (cmr_linear_cert_prove [comb] goal);

  let loose = ASSUME (le a (lit cmr_zero)) in
  let bad = le (lit cmr_one) a in
  ignore (expect_failure "direct: unprovable linear bridge refused"
    (fun s -> starts_with "CMR_CERT_NOMATCH" s || starts_with "CMR_ARITH_GUARD" s)
    (fun () -> cmr_linear_cert_prove [loose] bad))
;;

Printf.printf "#   BRIDGE_CMUL_CERT_OK checks=%d failures=%d\n%!" !checks !failures;;
if !failures <> 0 then exit 1;;
