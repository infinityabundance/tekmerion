(* Driver for tests/simplex_zero_skip_selftest.sh (T11.141.1).
 *
 * The shell script prepends tests/simplex_zero_skip_shim.ml, the three
 * production `*_cert_lp_feasible' functions extracted verbatim from
 * tools/bridge_cmul.ml, tools/bridge_fwd_mont.ml and tools/bridge.ml, and
 * tests/simplex_zero_skip_support.ml.  This driver supplies the deterministic
 * test systems, differential checks against the dense reference, failure
 * message parity, certificate multiplier reconstruction and objective/RHS
 * semantics checks. *)

let generate_cases () =
  let hand =
    [ mk_case "feasible_1x2" "feasible"
        [[1; 1]] [2] 2;
      mk_case "feasible_diag_rational" "feasible"
        [[2; 0]; [0; 3]] [1; 3] 2;
      mk_case "feasible_empty" "feasible"
        [] [] 2;
      mk_case "infeasible_negative_rhs" "infeasible"
        [[1; 1]] [-1] 2;
      mk_case "infeasible_conflicting_equalities" "infeasible"
        [[1; 0]; [1; 0]] [1; 2] 2;
      mk_case "degenerate_duplicate_rows" "degenerate"
        [[1; 1]; [1; 1]] [1; 1] 2;
      mk_case "degenerate_zero_rhs_single" "degenerate"
        [[1; 1]] [0] 2;
      mk_case "degenerate_zero_rhs_duplicate" "degenerate"
        [[1; 2]; [1; 2]] [0; 0] 2;
      mk_case "integer_cut_fractional_diag" "integer-cut"
        [[2; 0]; [0; 2]] [1; 1] 2;
      mk_case "integer_cut_three" "integer-cut"
        [[2; 1]; [1; 2]] [1; 1] 2;
      mk_case "integer_cut_negative_rhs" "integer-cut"
        [[3; -1]; [1; 3]] [1; -2] 2;
      mk_case "denominator_three_by_three" "feasible"
        [[1; 2; 3]; [2; 1; 0]; [0; 2; 1]] [3; 2; 1] 3;
      mk_case "infeasible_three_by_three" "infeasible"
        [[1; 0; 1]; [0; 1; 1]; [1; 1; 0]] [1; 1; -1] 3;
      mk_case "degenerate_cycle_style" "degenerate"
        [[1; 1; 1]; [1; -1; 0]; [0; 1; -1]] [0; 0; 0] 3;
    ] in
  let generated =
    let rows, rhs, _ = gen_feasible_sparse 12 30 3 2 101 in
    let c1 = { cname = "gen_feasible_sparse_12x30_s101";
               ckind = "feasible";
               matrix = mat_of_int_arrays rows;
               rhs = nums_of_int_array rhs; ncols = 30 } in
    let rows2 = gen_sparse_rows 12 30 3 2 202 in
    let rhs2 = Array.init 12 (fun r -> if r = 11 then -1 else 0) in
    let c2 = { cname = "gen_cert_sparse_12x30_s202";
               ckind = "integer-cut";
               matrix = mat_of_int_arrays rows2;
               rhs = nums_of_int_array rhs2; ncols = 30 } in
    let rows3, rhs3, _ = gen_feasible_sparse 18 40 4 3 303 in
    let c3 = { cname = "gen_feasible_sparse_18x40_s303";
               ckind = "feasible";
               matrix = mat_of_int_arrays rows3;
               rhs = nums_of_int_array rhs3; ncols = 40 } in
    let rows4 = Array.init 8 (fun r ->
        Array.init 20 (fun j ->
            if r = 0 || r = 1 then (if j mod 2 = 0 then 1 else 0)
            else ((r + j) mod 3) - 1)) in
    let z0 = Array.init 20 (fun j -> if j mod 4 = 0 then 1 else 0) in
    let rhs4 = Array.init 8 (fun r ->
        let s = ref 0 in
        for j = 0 to 19 do s := !s + rows4.(r).(j) * z0.(j) done;
        !s) in
    let c4 = { cname = "gen_degenerate_duplicate_8x20";
               ckind = "degenerate";
               matrix = mat_of_int_arrays rows4;
               rhs = nums_of_int_array rhs4; ncols = 20 } in
    let rows5, rhs5, _ = gen_feasible_sparse 20 50 4 3 505 in
    let c5 = { cname = "gen_feasible_sparse_20x50_s505";
               ckind = "feasible";
               matrix = mat_of_int_arrays rows5;
               rhs = nums_of_int_array rhs5; ncols = 50 } in
    let rows6 = Array.init 10 (fun r ->
        Array.init 24 (fun j ->
            let v = ((r * 7 + j * 5) mod 7) - 3 in
            if v = 0 then 1 else v)) in
    let rhs6 = Array.init 10 (fun r -> ((r * 3) mod 5) - 2) in
    let c6 = { cname = "gen_mixed_10x24";
               ckind = "infeasible";
               matrix = mat_of_int_arrays rows6;
               rhs = nums_of_int_array rhs6; ncols = 24 } in
    [c1; c2; c3; c4; c5; c6] in
  hand @ generated;;

(* ------------------------------------------------------------------------- *)
(* Differential checks over the cases.                                       *)
(* ------------------------------------------------------------------------- *)

let compare_result_internal name dense skip =
  check (name ^ ": dense/skip iterations equal")
    (dense.iterations = skip.iterations);
  check (name ^ ": dense/skip pivot trace equal")
    (same_trace dense.trace skip.trace);
  check (name ^ ": dense/skip outcome equal")
    (same_outcome dense.outcome skip.outcome);
  check (name ^ ": dense/skip stats equal")
    (same_stats dense.stats skip.stats);
  check (name ^ ": dense/skip final basis equal")
    (same_int_array dense.final_basis skip.final_basis);
  check (name ^ ": objective RHS sentinel untouched (dense and skip)")
    (dense.obj_rhs_untouched && skip.obj_rhs_untouched);
  match dense.outcome, skip.outcome with
  | Ok _, Ok _ ->
      check (name ^ ": dense/skip final tableau equal")
        (same_num_matrix dense.final_tab skip.final_tab);
      check (name ^ ": dense/skip final reduced costs equal")
        (same_num_array dense.final_obj skip.final_obj)
  | _ -> ();;

let () =
  let cases = generate_cases () in
  List.iter (fun c ->
      let label = c.cname in
      Printf.printf "# case %s kind=%s rows=%d cols=%d\n%!"
        c.cname c.ckind (Array.length c.matrix) c.ncols;
      let dense_out = run_prod dense_lp_feasible c.matrix c.rhs c.ncols in
      let skip_out = run_prod skip_lp_feasible c.matrix c.rhs c.ncols in
      let cmr_out = run_prod cmr_cert_lp_feasible c.matrix c.rhs c.ncols in
      let fwd_out = run_prod fwd_cert_lp_feasible c.matrix c.rhs c.ncols in
      let blc_out = run_prod blc_cert_lp_feasible c.matrix c.rhs c.ncols in
      check (label ^ ": dense reference matches zero-skip reference")
        (same_outcome dense_out skip_out);
      check (label ^ ": cmr production matches dense reference")
        (same_outcome cmr_out dense_out);
      check (label ^ ": fwd production matches dense reference")
        (same_outcome fwd_out dense_out);
      check (label ^ ": blc production matches dense reference")
        (same_outcome blc_out dense_out);
      (match dense_out with
       | Error msg ->
           let fwd_expected = reproject_msg "CMR_CERT" "FWD_CERT" msg in
           let blc_expected = reproject_msg "CMR_CERT" "BLC_CERT" msg in
           check (label ^ ": cmr/fwd/blc failure messages aligned")
             (same_outcome cmr_out (Error msg) &&
              same_outcome fwd_out (Error fwd_expected) &&
              same_outcome blc_out (Error blc_expected))
       | Ok _ -> ());
      let dense_inst =
        instrumented_lp ~skip:false ~prefix:"CMR_CERT" c.matrix c.rhs c.ncols in
      let skip_inst =
        instrumented_lp ~skip:true ~prefix:"CMR_CERT" c.matrix c.rhs c.ncols in
      check (label ^ ": instrumented dense matches uninstrumented dense")
        (same_outcome dense_inst.outcome dense_out);
      check (label ^ ": instrumented skip matches uninstrumented skip")
        (same_outcome skip_inst.outcome skip_out);
      check (label ^ ": instrumented skip matches cmr production")
        (same_outcome skip_inst.outcome cmr_out);
      check (label ^ ": instrumented skip matches fwd production")
        (same_outcome skip_inst.outcome
           (match fwd_out with
            | Error msg ->
                Error (reproject_msg "FWD_CERT" "CMR_CERT" msg)
            | ok -> ok));
      check (label ^ ": instrumented skip matches blc production")
        (same_outcome skip_inst.outcome
           (match blc_out with
            | Error msg ->
                Error (reproject_msg "BLC_CERT" "CMR_CERT" msg)
            | ok -> ok));
      compare_result_internal label dense_inst skip_inst;
      check (label ^ ": zero-skip work accounting")
        (dense_inst.stats.update_slots = dense_inst.stats.dense_update_slots &&
         dense_inst.stats.update_slots =
           skip_inst.stats.update_slots + skip_inst.stats.zero_update_skips &&
         skip_inst.stats.update_slots + skip_inst.stats.zero_update_skips =
           skip_inst.stats.dense_update_slots &&
         dense_inst.stats.norm_divs - skip_inst.stats.norm_divs =
           skip_inst.stats.norm_zero_skips &&
         skip_inst.stats.nonzero_mults = skip_inst.stats.update_slots &&
         dense_inst.stats.nonzero_mults = skip_inst.stats.nonzero_mults);
      (if c.ckind = "feasible" || c.ckind = "infeasible" then
         match dense_out with
         | Ok _ -> ()
         | Error _ -> check (label ^ ": expected no failure") false)
    ) cases;;

(* ------------------------------------------------------------------------- *)
(* Explicit matrix/rhs mismatch failure messages on all three bridges.       *)
(* ------------------------------------------------------------------------- *)

let () =
  let matrix = mat_of_ints [[1; 1]] in
  let rhs = nums_of_ints [1; 2] in
  let cmr = run_prod cmr_cert_lp_feasible matrix rhs 2 in
  let fwd = run_prod fwd_cert_lp_feasible matrix rhs 2 in
  let blc = run_prod blc_cert_lp_feasible matrix rhs 2 in
  check "mismatch: cmr exact failure message"
    (same_outcome cmr (Error "CMR_CERT: simplex matrix/rhs row mismatch"));
  check "mismatch: fwd exact failure message"
    (same_outcome fwd (Error "FWD_CERT: simplex matrix/rhs row mismatch"));
  check "mismatch: blc exact failure message"
    (same_outcome blc (Error "BLC_CERT: simplex matrix/rhs row mismatch"));
  let dense = run_prod dense_lp_feasible matrix rhs 2 in
  let skip = run_prod skip_lp_feasible matrix rhs 2 in
  check "mismatch: dense/skip reference messages equal"
    (same_outcome dense skip &&
     same_outcome dense (Error "CMR_CERT: simplex matrix/rhs row mismatch"));
  let di = instrumented_lp ~skip:false matrix rhs 2 in
  let si = instrumented_lp ~skip:true matrix rhs 2 in
  check "mismatch: instrumented dense/skip messages equal"
    (same_outcome di.outcome si.outcome &&
     same_outcome di.outcome (Error "CMR_CERT: simplex matrix/rhs row mismatch"));
;;

(* ------------------------------------------------------------------------- *)
(* Iteration-limited failure parity (instrumented copies with small budget). *)
(* The production functions keep the fixed 20000 budget; the instrumented    *)
(* copies exercise the same refusal branch and exact message.                *)
(* ------------------------------------------------------------------------- *)

let () =
  let rows = gen_sparse_rows 10 25 3 2 909 in
  let matrix = mat_of_int_arrays rows in
  let rhs = nums_of_int_array (Array.init 10 (fun r ->
      if r = 0 then 1 else 0)) in
  let dense_inst =
    instrumented_lp ~skip:false ~prefix:"FWD_CERT" ~max_iterations:2
      matrix rhs 25 in
  let skip_inst =
    instrumented_lp ~skip:true ~prefix:"FWD_CERT" ~max_iterations:2
      matrix rhs 25 in
  check "iteration limit: dense/skip both refuse at budget"
    (same_outcome dense_inst.outcome skip_inst.outcome &&
     same_outcome dense_inst.outcome
       (Error "FWD_CERT: simplex iteration budget exceeded"));
  check "iteration limit: identical iteration count and trace"
    (dense_inst.iterations = skip_inst.iterations &&
     dense_inst.iterations = 3 &&
     same_trace dense_inst.trace skip_inst.trace);
  check "iteration limit: objective RHS untouched"
    (dense_inst.obj_rhs_untouched && skip_inst.obj_rhs_untouched);
  check "iteration limit: zero-skip work accounting"
    (dense_inst.stats.update_slots = dense_inst.stats.dense_update_slots &&
     skip_inst.stats.update_slots + skip_inst.stats.zero_update_skips =
       skip_inst.stats.dense_update_slots &&
     dense_inst.stats.norm_divs - skip_inst.stats.norm_divs =
       skip_inst.stats.norm_zero_skips);
;;

(* ------------------------------------------------------------------------- *)
(* Certificate multiplier reconstruction and exact rational coefficients.    *)
(*                                                                           *)
(* Builds the exact Phase-I matrix layout used by cert_nonneg: m_atoms atom *)
(* rows plus one constant row; equality columns as +/- pairs, inequality     *)
(* columns, and the negated-goal column.  Reconstructs lam/mu/nu from z and  *)
(* verifies dense and zero-skip produce identical rational multipliers and   *)
(* that the combination equals the goal-negation constant -1.               *)
(* ------------------------------------------------------------------------- *)

type lf = { coeffs : Num.num array; const : Num.num };;

let lf_zero n = { coeffs = Array.make n num_0; const = num_0 };;

let lf_scale k f =
  { coeffs = Array.map (fun c -> Num.mult_num k c) f.coeffs;
    const = Num.mult_num k f.const };;

let lf_add a b =
  { coeffs = Array.init (Array.length a.coeffs) (fun k ->
        Num.add_num a.coeffs.(k) b.coeffs.(k));
    const = Num.add_num a.const b.const };;

let build_cert_system n_atoms eqs ineqs goal_neg =
  let n_eq = List.length eqs in
  let n_ineq = List.length ineqs in
  let total_col = 2 * n_eq + n_ineq in
  let ncols = total_col + 1 in
  let m = n_atoms + 1 in
  let matrix = Array.init m (fun _ -> Array.make ncols num_0) in
  let eq_arr = Array.of_list eqs in
  let ineq_arr = Array.of_list ineqs in
  for r = 0 to m - 1 do
    let coeff f = if r < n_atoms then f.coeffs.(r) else f.const in
    for k = 0 to n_eq - 1 do
      let c = coeff eq_arr.(k) in
      matrix.(r).(k) <- c;
      matrix.(r).(n_eq + k) <- Num.minus_num c
    done;
    for j = 0 to n_ineq - 1 do
      matrix.(r).(2 * n_eq + j) <- coeff ineq_arr.(j)
    done;
    matrix.(r).(total_col) <- coeff goal_neg
  done;
  let rhs = Array.init m (fun r ->
      if r < n_atoms then num_0 else Num.minus_num num_1) in
  matrix, rhs, ncols, total_col;;

let reconstruct_multipliers n_eq n_ineq z =
  let lam = Array.init n_eq (fun k ->
      Num.sub_num z.(k) z.(n_eq + k)) in
  let mu = Array.init n_ineq (fun j -> z.(2 * n_eq + j)) in
  let nu = z.(2 * n_eq + n_ineq) in
  lam, mu, nu;;

let combine_forms eqs ineqs goal_neg lam mu nu =
  let n = Array.length goal_neg.coeffs in
  let acc = ref (lf_zero n) in
  Array.iteri (fun k w ->
      acc := lf_add !acc (lf_scale w (List.nth eqs k))) lam;
  Array.iteri (fun j w ->
      acc := lf_add !acc (lf_scale w (List.nth ineqs j))) mu;
  lf_add !acc (lf_scale nu goal_neg);;

let () =
  let x0 = { coeffs = [| i 2; i 0 |]; const = num_0 } in
  let x1 = { coeffs = [| i 0; i 2 |]; const = num_0 } in
  let g0 = { coeffs = [| i 1; i 0 |]; const = i (-1) } in
  let g1 = { coeffs = [| i 0; i 1 |]; const = num_0 } in
  let g2 = { coeffs = [| i 0; i (-1) |]; const = num_0 } in
  let goal_neg = { coeffs = [| i 1; i 1 |]; const = i (-1) } in
  let eqs = [x0; x1] and ineqs = [g0; g1; g2] in
  let matrix, rhs, ncols, total_col =
    build_cert_system 2 eqs ineqs goal_neg in
  let dense = instrumented_lp ~skip:false matrix rhs ncols in
  let skip = instrumented_lp ~skip:true matrix rhs ncols in
  let cmr = run_prod cmr_cert_lp_feasible matrix rhs ncols in
  let fwd = run_prod fwd_cert_lp_feasible matrix rhs ncols in
  let blc = run_prod blc_cert_lp_feasible matrix rhs ncols in
  check "certificate: system is feasible"
    (match dense.outcome with Ok (Some _) -> true | _ -> false);
  check "certificate: dense/skip outcomes identical"
    (same_outcome dense.outcome skip.outcome);
  check "certificate: all three production bridges match instrumented skip"
    (same_outcome cmr skip.outcome && same_outcome fwd skip.outcome &&
     same_outcome blc skip.outcome);
  check "certificate: dense/skip final tableau and reduced costs identical"
    (same_num_matrix dense.final_tab skip.final_tab &&
     same_num_array dense.final_obj skip.final_obj &&
     same_trace dense.trace skip.trace &&
     dense.iterations = skip.iterations);
  (match dense.outcome, skip.outcome, cmr, fwd, blc with
   | Ok (Some zd), Ok (Some zs), Ok (Some zc), Ok (Some zf), Ok (Some zb) ->
       let n_eq = List.length eqs and n_ineq = List.length ineqs in
       let lam_d, mu_d, nu_d = reconstruct_multipliers n_eq n_ineq zd in
       let lam_s, mu_s, nu_s = reconstruct_multipliers n_eq n_ineq zs in
       check "certificate: lam multipliers identical and rational"
         (same_num_array lam_d lam_s &&
          Array.exists (fun w -> not (Num.is_integer_num w)) lam_d);
       check "certificate: mu multipliers identical"
         (same_num_array mu_d mu_s);
       check "certificate: nu multiplier identical"
         (Num.eq_num nu_d nu_s);
       check "certificate: production cmr/fwd/blc multipliers identical"
         (same_num_array zc zd && same_num_array zf zd &&
          same_num_array zb zd);
       let comb = combine_forms eqs ineqs goal_neg lam_d mu_d nu_d in
       check "certificate: exact rational identity to -1"
         (Array.for_all (fun c -> Num.eq_num c num_0) comb.coeffs &&
          Num.eq_num comb.const (Num.minus_num num_1));
       check "certificate: total_col index excludes trailing goal column"
         (total_col = ncols - 1 && Array.length zd = ncols)
   | _ -> check "certificate: feasible solution vector exposed" false)
;;

(* ------------------------------------------------------------------------- *)
(* Objective/RHS semantics: on a pivot with nonzero RHS, the objective row   *)
(* excludes the RHS column in both dense and zero-skip; final reduced costs  *)
(* agree exactly and the sentinel RHS slot is never updated.                 *)
(* ------------------------------------------------------------------------- *)

let () =
  let matrix = mat_of_ints [[2; 1; 0]; [0; 1; 2]] in
  let rhs = nums_of_ints [3; 4] in
  let dense = instrumented_lp ~skip:false matrix rhs 3 in
  let skip = instrumented_lp ~skip:true matrix rhs 3 in
  check "objective rhs: both runs feasible"
    (match dense.outcome, skip.outcome with
     | Ok (Some _), Ok (Some _) -> true
     | _ -> false);
  check "objective rhs: sentinel untouched in both modes"
    (dense.obj_rhs_untouched && skip.obj_rhs_untouched);
  check "objective rhs: reduced costs exactly identical"
    (same_num_array dense.final_obj skip.final_obj);
  check "objective rhs: dense/skip trace and iterations identical"
    (same_trace dense.trace skip.trace &&
     dense.iterations = skip.iterations);
  check "objective rhs: objective update slots exclude RHS"
    (skip.stats.update_slots + skip.stats.zero_update_skips =
     skip.stats.dense_update_slots &&
     dense.stats.update_slots = dense.stats.dense_update_slots);
;;

Printf.printf "#   SIMPLEX_ZERO_SKIP_OK checks=%d failures=%d\n%!"
  !checks !failures;;
if !failures <> 0 then exit 1;;
