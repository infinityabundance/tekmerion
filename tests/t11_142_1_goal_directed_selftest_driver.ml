(* Driver for tests/t11_142_1_goal_directed_selftest.sh.
 *
 * Exercises the shipped goal-directed premise selection in `cmr_q_prove_all`
 * over abstract integer atoms (no task/register/modulus literals):
 *   - a goal proven directly by propagation (checked derivation);
 *   - a goal with a genuinely reduced support set;
 *   - fallback on an inconclusive goal where the reduced closure is too small;
 *   - branch-local mutable state (cmr_contra_ref) restoration;
 *   - an integer-rounding (ceiling/floor) contradiction explained by the
 *     existing exact certificate path;
 *   - equality negation with both directions eliminated, including a case
 *     where existing certified bounds already rule branches out and a false
 *     endpoint refused.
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

let stamp_ok th = List.for_all (fun s -> List.mem s [1;2;3]) (stamp_of th);;

let lit k = bridge_int_lit (Num.num_of_int k);;
let le a b = BRIDGE_INT_LE a b;;
let eq a b = mk_eq(a,b);;
let add a b = mk_binop bridge_int_add_tm a b;;
let mul a b = mk_binop bridge_int_mul_tm a b;;
let ivar s = mk_var(s, `:int`);;

let row_of_th th =
  match bridge_lf_row_of_thm th with
  | Some f -> (th, f)
  | None -> failwith "t11_142_1: equation is not linear";;

let tbl_add_lo tbl atom v th =
  let (lo,hi) = cmr_tbl_find tbl atom in
  let lo' = match lo with Some _ -> lo | None -> Some(v,th) in
  cmr_tbl_set tbl atom (lo', hi);;

let tbl_add_hi tbl atom v th =
  let (lo,hi) = cmr_tbl_find tbl atom in
  let hi' = match hi with Some _ -> hi | None -> Some(v,th) in
  cmr_tbl_set tbl atom (lo, hi');;

let premise_terms ths =
  List.concat (List.map (fun th -> concl th :: hyp th) ths);;

let result_ok name th goal premises =
  check (name ^ ": conclusion") (aconv (concl th) goal);
  check (name ^ ": assumptions bounded") (stamp_ok th);
  let allowed = premise_terms premises in
  check (name ^ ": hypotheses come from premises")
    (List.for_all (fun h -> List.exists (aconv h) allowed) (hyp th));;

(* Deterministic small context used by several cases: x + y = 10 with
   x,y in [0,10] (x in [0,10], y in [0,3]). *)
let xy_context () =
  let x = ivar "gd_x" and y = ivar "gd_y" in
  let hrow = ASSUME (eq (add x y) (lit 10)) in
  let hx0 = ASSUME (le (lit 0) x) and hx10 = ASSUME (le x (lit 10)) in
  let hy0 = ASSUME (le (lit 0) y) and hy3 = ASSUME (le y (lit 3)) in
  let tbl = [] in
  let tbl = tbl_add_lo tbl x cmr_zero hx0 in
  let tbl = tbl_add_hi tbl x (Num.num_of_int 10) hx10 in
  let tbl = tbl_add_lo tbl y cmr_zero hy0 in
  let tbl = tbl_add_hi tbl y (Num.num_of_int 3) hy3 in
  (x, y, [row_of_th hrow], [hrow; hx0; hx10; hy0; hy3], tbl);;

(* --- 1. Direct propagation proves the goal ---------------------------- *)

let () =
  cmr_stat_enabled := true;
  cmr_stat_reset ();
  let (x, _, rows, premises, tbl) = xy_context () in
  let goal = le (lit 7) x in
  let th = cmr_q_prove_all "t_direct" rows [] tbl goal in
  result_ok "direct-prop" th goal premises;
  check "direct-prop: outcome is propagation"
    (!cmr_stat_q_total = 1 && !cmr_stat_q_prop_proven = 1 &&
     !cmr_stat_q_fallback = 0 && !cmr_stat_q_reduced = 0 &&
     !cmr_stat_q_refused = 0);
;;

(* --- 2. Genuine reduced support set ----------------------------------- *)

let () =
  cmr_stat_reset ();
  let x = ivar "rd_x" and y = ivar "rd_y" and z = ivar "rd_z" in
  let hxy = ASSUME (le x y) in
  let hyz = ASSUME (le y z) in
  let extras = ref [hxy; hyz] in
  let rows = ref [] in
  let tbl = ref [] in
  List.iter (fun a ->
      let lo = ASSUME (le (lit 0) a) and hi = ASSUME (le a (lit 100)) in
      tbl := tbl_add_lo !tbl a cmr_zero lo;
      tbl := tbl_add_hi !tbl a (Num.num_of_int 100) hi;
      extras := !extras @ [lo; hi]) [x; y; z];
  for i = 1 to 12 do
    let u = ivar ("rd_u" ^ string_of_int i) in
    let hrow = ASSUME (eq (mul (lit 2) u) (lit (2 * i))) in
    rows := !rows @ [row_of_th hrow];
    let lo = ASSUME (le (lit 0) u) and hi = ASSUME (le u (lit 1000)) in
    tbl := tbl_add_lo !tbl u cmr_zero lo;
    tbl := tbl_add_hi !tbl u (Num.num_of_int 1000) hi;
    extras := !extras @ [lo; hi]
  done;
  let all_rows = List.map fst !rows in
  let premises = !extras @ all_rows in
  let goal = le x z in
  let th = cmr_q_prove_all "t_reduced" !rows !extras !tbl goal in
  result_ok "reduced-support" th goal premises;
  check "reduced-support: outcome and smaller premise bundle"
    (!cmr_stat_q_total = 1 && !cmr_stat_q_reduced = 1 &&
     !cmr_stat_q_prop_proven = 0 && !cmr_stat_q_fallback = 0 &&
     !cmr_stat_q_refused = 0 &&
     !cmr_stat_q_prem_reduced_calls >= 1 &&
     !cmr_stat_q_prem_reduced_max < !cmr_stat_q_prem_before_max &&
     !cmr_stat_q_prem_reduced_max <= 32);
;;

(* --- 3. Fallback on an inconclusive (over-wide chain) goal ------------- *)

let () =
  cmr_stat_reset ();
  let n = 15 in
  let xs = Array.init n (fun i -> ivar ("fb_x" ^ string_of_int i)) in
  let edges = ref [] in
  for i = 0 to n - 2 do
    edges := !edges @ [ASSUME (le xs.(i) xs.(i + 1))]
  done;
  let bounds = ref [] in
  let tbl = ref [] in
  Array.iter (fun a ->
      let lo = ASSUME (le (lit 0) a) and hi = ASSUME (le a (lit 100)) in
      tbl := tbl_add_lo !tbl a cmr_zero lo;
      tbl := tbl_add_hi !tbl a (Num.num_of_int 100) hi;
      bounds := !bounds @ [lo; hi]) xs;
  let premises = !edges @ !bounds in
  let goal = le xs.(0) xs.(n - 1) in
  let th = cmr_q_prove_all "t_fallback" [] premises !tbl goal in
  result_ok "fallback" th goal premises;
  check "fallback: reduced attempt misses the long chain and full solver closes"
    (!cmr_stat_q_total = 1 && !cmr_stat_q_fallback = 1 &&
     !cmr_stat_q_reduced = 0 && !cmr_stat_q_prop_proven = 0 &&
     !cmr_stat_q_refused = 0 &&
     !cmr_stat_q_prem_reduced_calls >= 1 &&
     !cmr_stat_q_prem_full_calls = 1);
;;

(* --- 4. Branch-local state restoration -------------------------------- *)

let () =
  cmr_stat_reset ();
  cmr_contra_ref := None;
  let (x, _, rows, _, tbl) = xy_context () in
  let goal = le (lit 7) x in
  ignore (cmr_q_prove_all "t_restore_none" rows [] tbl goal);
  check "state-restore: None survives speculative contradiction"
    (match !cmr_contra_ref with None -> true | Some _ -> false);
  let sentinel = ASSUME `F` in
  cmr_contra_ref := Some sentinel;
  ignore (cmr_q_prove_all "t_restore_some" rows [] tbl goal);
  check "state-restore: prior contradiction proof identity survives"
    (match !cmr_contra_ref with
     | Some th -> th == sentinel
     | None -> false);
  cmr_contra_ref := None;
;;

(* --- 5. Integer rounding explanation ---------------------------------- *)

let () =
  cmr_stat_reset ();
  let x = ivar "rn_x" in
  let ys = List.init 9 (fun i -> ivar ("rn_y" ^ string_of_int i)) in
  let lhs = List.fold_left (fun acc y -> add acc y) (mul (lit 2) x) ys in
  let hrow = ASSUME (eq lhs (lit 1)) in
  let rows = [row_of_th hrow] in
  let tbl = ref [] and premises = ref [hrow] in
  List.iter (fun y ->
      let lo = ASSUME (le (lit 0) y) and hi = ASSUME (le y (lit 0)) in
      tbl := tbl_add_lo !tbl y cmr_zero lo;
      tbl := tbl_add_hi !tbl y cmr_zero hi;
      premises := !premises @ [lo; hi]) ys;
  let goal = `F` in
  let th = cmr_q_prove_all "t_rounding" rows [] !tbl goal in
  check "rounding: contradiction conclusion" (aconv (concl th) goal);
  check "rounding: assumptions bounded" (stamp_ok th);
  let allowed = premise_terms !premises in
  check "rounding: hypotheses come from premises"
    (List.for_all (fun h -> List.exists (aconv h) allowed) (hyp th));
  check "rounding: integer-strengthened propagation, not fallback"
    (!cmr_stat_q_total = 1 && !cmr_stat_q_prop_proven = 1 &&
     !cmr_stat_q_fallback = 0 && !cmr_stat_q_refused = 0);
;;

(* --- 6. Equality negation --------------------------------------------- *)

let () =
  cmr_stat_reset ();
  let x = ivar "eq_x" and y = ivar "eq_y" in
  let hrow = ASSUME (eq (add x y) (lit 8)) in
  let rows = [row_of_th hrow] in
  let hy_lo = ASSUME (le (lit 3) y) and hy_hi = ASSUME (le y (lit 3)) in
  let tbl = [] in
  let tbl = tbl_add_lo tbl y (Num.num_of_int 3) hy_lo in
  let tbl = tbl_add_hi tbl y (Num.num_of_int 3) hy_hi in
  let goal = eq x (lit 5) in
  let th = cmr_q_prove_all "t_eq" rows [] tbl goal in
  result_ok "equality-negation" th goal [hrow; hy_lo; hy_hi];
  check "equality-negation: both disjuncts eliminated by propagation"
    (!cmr_stat_q_total = 1 && !cmr_stat_q_prop_proven = 1 &&
     !cmr_stat_q_eq_splits = 1 && !cmr_stat_q_fallback = 0 &&
     !cmr_stat_q_reduced = 0 && !cmr_stat_q_refused = 0);

  (* Existing certified bounds alone rule out both negation branches. *)
  cmr_stat_reset ();
  let x2 = ivar "eq2_x" in
  let lo2 = ASSUME (le (lit 5) x2) and hi2 = ASSUME (le x2 (lit 5)) in
  let tbl2 = [] in
  let tbl2 = tbl_add_lo tbl2 x2 (Num.num_of_int 5) lo2 in
  let tbl2 = tbl_add_hi tbl2 x2 (Num.num_of_int 5) hi2 in
  let th2 = cmr_q_prove_all "t_eq_bound" [] [] tbl2 (eq x2 (lit 5)) in
  result_ok "equality-negation-bound" th2 (eq x2 (lit 5)) [lo2; hi2];
  check "equality-negation-bound: existing bounds close both branches"
    (!cmr_stat_q_total = 1 && !cmr_stat_q_prop_proven = 1 &&
     !cmr_stat_q_fallback = 0 && !cmr_stat_q_refused = 0);

  (* A false endpoint is refused, never proved. *)
  cmr_stat_reset ();
  let refused = ref false in
  (try ignore (cmr_q_prove_all "t_eq_bad" rows [] tbl (eq x (lit 6)))
   with Failure _ -> refused := true);
  check "equality-negation: false endpoint refused" !refused;
;;

Printf.printf "T11_142_1_GOALDIR_OK checks=%d failures=%d\n%!" !checks !failures;;
if !failures <> 0 then failwith "T11_142_1_GOALDIR_FAIL";;
