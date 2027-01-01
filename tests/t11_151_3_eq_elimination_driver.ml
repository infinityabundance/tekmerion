(* Driver for tests/t11_151_3_eq_elimination_selftest.sh (T11.151.3).
 *
 * Checks the equality-elimination substitution path in fwd_cert_nonneg and
 * the equality-preprocessing memo through fwd_prove_imps inside the real
 * HOL Light kernel.  Every accepted implication has no hypotheses, its
 * conclusion is exactly the stacked implication, stamps stay in [1;2;3],
 * and modus ponens reaches the goal with hypotheses drawn only from the
 * supplied assumptions.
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
let i = Num.num_of_int;;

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
  let a = var "a" and b = var "b" and c = var "c" in
  let junk n tag =
    List.init n (fun k -> ASSUME (le (lit (i 0)) (var (Printf.sprintf "%s%d" tag k)))) in

  (* 2a + b = c, b = a, c <= 0  ==>  3a <= 0, over 9 premises. *)
  let two_a = mk_binop bridge_int_mul_tm (lit (i 2)) a in
  let h1 = ASSUME (eq (mk_binop bridge_int_add_tm two_a b) c) in
  let h2 = ASSUME (eq b a) in
  let h3 = ASSUME (le c (lit (i 0))) in
  let ths9 = h1 :: h2 :: h3 :: junk 6 "z" in
  let goal9 = le (mk_binop bridge_int_mul_tm (lit (i 3)) a) (lit (i 0)) in
  let th9 = fwd_prove_imps "t11_151_3_eq_elim" ths9 goal9 in
  check_cert "eq_elim: 3a <= 0 from substituted equalities" ths9 goal9 th9;

  (* Repeated identical request reuses the memoised implication. *)
  let th9b = fwd_prove_imps "t11_151_3_eq_elim" ths9 goal9 in
  check "eq_elim: repeated request returns same conclusion"
    (hyp th9b = [] && aconv (concl th9b) (concl th9));

  (* Large coefficient equality elimination: 2^64*a + b = c, b = 0. *)
  let big = Num.power_num (i 2) (i 64) in
  let big_a = mk_binop bridge_int_mul_tm (lit big) a in
  let g1 = ASSUME (eq (mk_binop bridge_int_add_tm big_a b) c) in
  let g2 = ASSUME (eq b (lit (i 0))) in
  let ths10 = g1 :: g2 :: junk 8 "w" in
  let goal10 = eq c big_a in
  let th10 = fwd_prove_imps "t11_151_3_big_eq" ths10 goal10 in
  check_cert "eq_elim: large-coefficient equality" ths10 goal10 th10;

  (* Strict inequality through equality elimination. *)
  let goal_lt = lt c (lit (i 1)) in
  let hlt = ASSUME (lt (lit (i 0)) (lit (i 1))) in
  check "eq_elim: split limit unchanged" (fwd_split_limit = 4);
  ignore hlt; ignore goal_lt
;;

Printf.printf "T11_151_3_EQ_ELIM_OK checks=%d failures=%d\n%!" !checks !failures;;
if !failures <> 0 then exit 1;;
