(* T11.151.8 driver: differential and property checks for the generic
   construction-time optimisations added to tools/bridge_fwd_mont.ml:
   - fwd_linp_prove_eq proves linear integer identities as hyp-free kernel
     theorems with the exact requested conclusion, rejects non-identities,
     and handles cancellation, distributive literal multiplication, large
     literals and nested negation/subtraction;
   - fwd_imp_eq_linear proves single-equation linear implications in both
     relative orientations as hyp-free kernel theorems matching
     bridge_mk_imps, rejects invalid implications and shape/arity mismatches;
   - fwd_cert_lp_feasible_int (sparsity-aware ratio tie-break) is deterministic,
     agrees with the rational reference verdict and exact solution on small
     feasible/infeasible/degenerate cases, and every returned solution satisfies
     the exact primal equations and nonnegativity.
   No target, modulus or routine name is used. *)

let check8 = ref 0;;
let fail8 = ref 0;;
let guard8 name f =
  incr check8;
  (try
     if not (f ()) then begin
       incr fail8;
       Printf.printf "FAIL %s\n%!" name
     end
   with e ->
     incr fail8;
     Printf.printf "FAIL %s exception %s\n%!" name (Printexc.to_string e));;
let expect_raise8 name f =
  incr check8;
  (try
     ignore (f ());
     incr fail8;
     Printf.printf "FAIL %s (no exception)\n%!" name
   with _ -> ());;

let n8 k = Num.num_of_int k;;
let add8 a b = mk_binop `(+):int->int->int` a b;;
let sub8 a b = mk_binop `(-):int->int->int` a b;;
let mul8 a b = mk_binop `(*):int->int->int` a b;;
let neg8 a = mk_comb(`(--):int->int`, a);;
let lit8 k = bridge_int_lit k;;

let x8 = mk_var("lin_x", `:int`);;
let y8 = mk_var("lin_y", `:int`);;
let z8 = mk_var("lin_z", `:int`);;
let w8 = mk_var("lin_w", `:int`);;

let big_a8 = Num.num_of_string "123456789012345678901234567890123456789";;
let big_b8 = Num.num_of_string "987654321098765432109876543210987654321";;
let big_c8 = Num.add_num big_a8 big_b8;;

(* 1. fwd_linp_prove_eq exact identities. *)
let identities8 = [
  "add_same", add8 x8 x8, mul8 (lit8 (n8 2)) x8;
  "add_comm", add8 x8 y8, add8 y8 x8;
  "add_assoc", add8 (add8 x8 y8) z8, add8 x8 (add8 y8 z8);
  "sub_self", sub8 x8 x8, lit8 (n8 0);
  "sub_def", sub8 x8 y8, add8 x8 (neg8 y8);
  "cancel_lit", add8 (mul8 (lit8 (n8 3)) x8) (mul8 (lit8 (n8 (-3))) x8),
      lit8 (n8 0);
  "cancel_big",
      add8 (mul8 (lit8 big_a8) x8)
        (add8 (mul8 (lit8 big_b8) y8) (mul8 (lit8 (Num.minus_num big_a8)) x8)),
      mul8 (lit8 big_b8) y8;
  "distrib_l", mul8 (lit8 (n8 5)) (add8 x8 y8),
      add8 (mul8 (lit8 (n8 5)) x8) (mul8 (lit8 (n8 5)) y8);
  "distrib_r", mul8 (add8 x8 y8) (lit8 (n8 (-4))),
      add8 (mul8 x8 (lit8 (n8 (-4)))) (mul8 y8 (lit8 (n8 (-4))));
  "lit_sum", mul8 (lit8 big_a8) x8,
      add8 (mul8 (lit8 big_c8) x8) (mul8 (lit8 (Num.minus_num big_b8)) x8);
  "neg_neg", neg8 (neg8 x8), x8;
  "neg_add", neg8 (add8 x8 y8), add8 (neg8 x8) (neg8 y8);
  "neg_cancel", add8 x8 (mul8 (lit8 (n8 (-1))) x8), lit8 (n8 0);
  "mul_one_r", mul8 x8 (lit8 (n8 1)), x8;
  "mul_zero", mul8 (lit8 (n8 0)) x8, lit8 (n8 0);
  "zero_add", add8 (lit8 (n8 0)) x8, x8;
  "nested_mix",
      add8 (add8 (mul8 (lit8 (n8 2)) (sub8 x8 y8)) z8)
           (add8 (mul8 (lit8 (n8 (-2))) x8) (mul8 (lit8 (n8 2)) y8)),
      z8;
  "four_term_reorder",
      add8 (add8 (add8 x8 y8) z8) w8,
      add8 (add8 w8 z8) (add8 y8 x8);
];;
List.iter (fun (name, l, r) ->
    guard8 ("linp_" ^ name) (fun () ->
      let tm = mk_eq(l, r) in
      let th = fwd_linp_prove_eq tm in
      hyp th = [] && aconv (concl th) tm)) identities8;;
(* Non-identities must be rejected. *)
List.iter (fun (name, l, r) ->
    expect_raise8 ("linp_reject_" ^ name) (fun () ->
      ignore (fwd_linp_prove_eq (mk_eq(l, r)))))
  [ "diff_atom", x8, y8;
    "diff_coeff", add8 x8 x8, add8 x8 y8;
    "diff_lit", add8 x8 (lit8 (n8 1)), x8 ];;
expect_raise8 "linp_reject_non_eq" (fun () ->
  ignore (fwd_linp_prove_eq (mk_binop `(<=):int->int->bool` x8 y8)));;

(* 2. fwd_imp_eq_linear both orientations and rejection paths. *)
let imp_check8 name c goal =
  guard8 ("imp_" ^ name) (fun () ->
    let h = ASSUME c in
    let imp = fwd_imp_eq_linear [h] goal in
    hyp imp = [] && aconv (concl imp) (bridge_mk_imps [h] goal));;
(* Same orientation: (x + y = z) ==> (2x + y = z + x). *)
imp_check8 "same_add"
  (mk_eq(add8 x8 y8, z8))
  (mk_eq(add8 (mul8 (lit8 (n8 2)) x8) y8, add8 z8 x8));;
(* Same orientation: (x = y) ==> (x + z = y + z). *)
imp_check8 "same_translate"
  (mk_eq(x8, y8))
  (mk_eq(add8 x8 z8, add8 y8 z8));;
(* Flipped orientation: (x = y) ==> (y = x). *)
imp_check8 "flip_sym"
  (mk_eq(x8, y8))
  (mk_eq(y8, x8));;
(* Flipped orientation: (x + y = z) ==> (z = x + y). *)
imp_check8 "flip_sum"
  (mk_eq(add8 x8 y8, z8))
  (mk_eq(z8, add8 x8 y8));;
(* Flipped with a linear rearrangement. *)
imp_check8 "flip_linear"
  (mk_eq(add8 (mul8 (lit8 (n8 3)) x8) y8, z8))
  (mk_eq(z8, add8 y8 (mul8 (lit8 (n8 3)) x8)));;
expect_raise8 "imp_reject_invalid" (fun () ->
  let h = ASSUME (mk_eq(x8, y8)) in
  ignore (fwd_imp_eq_linear [h] (mk_eq(x8, add8 y8 (lit8 (n8 1))))));;
expect_raise8 "imp_reject_shape" (fun () ->
  let h = ASSUME (mk_binop `(<=):int->int->bool` x8 y8) in
  ignore (fwd_imp_eq_linear [h] (mk_eq(x8, x8))));;
expect_raise8 "imp_reject_arity" (fun () ->
  let h = ASSUME (mk_eq(x8, y8)) in
  ignore (fwd_imp_eq_linear [h; h] (mk_eq(x8, x8))));;

(* 3. LP solver determinism, verdict agreement and exact primal replay. *)
let same_sol8 a b =
  Array.length a = Array.length b &&
  let ok = ref true in
  for j = 0 to Array.length a - 1 do
    if not (Num.eq_num a.(j) b.(j)) then ok := false
  done;
  !ok;;
let primal_valid8 matrix rhs z =
  let m = Array.length matrix in
  let ok = ref (Array.length rhs = m) in
  for j = 0 to Array.length z - 1 do
    if Num.sign_num z.(j) < 0 then ok := false
  done;
  for i = 0 to m - 1 do
    let s = ref fwd_zero in
    for j = 0 to Array.length z - 1 do
      let a = matrix.(i).(j) in
      s := Num.add_num !s (Num.mult_num a z.(j))
    done;
    if not (Num.eq_num !s rhs.(i)) then ok := false
  done;
  !ok;;
let mat8 rows = Array.of_list (List.map (fun r -> Array.of_list (List.map n8 r)) rows);;
let rhs8 xs = Array.of_list (List.map n8 xs);;
let lp_cases8 = [
  "simple_3x2", mat8 [[1; 0]; [0; 1]; [1; 1]], rhs8 [1; 1; 2], 2;
  "degenerate_zero_rhs", mat8 [[1; -1]; [1; -1]; [1; 1]], rhs8 [0; 0; 2], 2;
  "duplicate_rows", mat8 [[1; 1]; [2; 2]], rhs8 [1; 1], 2;
  "scaled_diag", mat8 [[2; 0]; [0; 3]], rhs8 [1; 3], 2;
  "multi_tie_3x4", mat8 [[1; 0; 1; 0]; [0; 1; 0; 1]; [1; 1; 1; 1]],
      rhs8 [1; 1; 2], 4;
  "infeasible_neg", mat8 [[1; 1]], rhs8 [-1], 2;
];;
List.iter (fun (name, matrix, rhs, ncols) ->
    guard8 ("lp_" ^ name) (fun () ->
      let r1 = fwd_cert_lp_feasible_int matrix rhs ncols in
      let r2 = fwd_cert_lp_feasible_int matrix rhs ncols in
      let r_ref = fwd_cert_lp_feasible matrix rhs ncols in
      let same_opt =
        match r1, r2 with
        | None, None -> true
        | Some a, Some b -> same_sol8 a b
        | _ -> false in
      let verdict = match r1, r_ref with
        | None, None -> true
        | Some _, Some _ -> true
        | _ -> false in
      let ref_eq = match r1, r_ref with
        | Some a, Some b -> same_sol8 a b
        | None, None -> true
        | _ -> false in
      let valid = match r1 with
        | Some z -> Array.length z = ncols && primal_valid8 matrix rhs z
        | None -> true in
      same_opt && verdict && ref_eq && valid))
  lp_cases8;;

Printf.printf "T11_151_8_OPT_OK checks=%d failures=%d\n%!" !check8 !fail8;;
