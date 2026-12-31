(* Driver for tests/t11_148_2_equality_elimination_selftest.sh.
 *
 * The shell script prepends tests/bridge_cmul_cert_shim.ml and the block
 * between BEGIN/END CMR_CERT_STANDALONE in tools/bridge_cmul.ml, so every
 * assertion runs inside the real HOL Light kernel.  All terms are abstract
 * variables and small constants; no task, register, modulus or atom name
 * appears.  Checks:
 *   - equality elimination and the full solver give the same theorem/outcome
 *     on feasible, infeasible, degenerate/dependent and inconsistent systems
 *     with equality hypotheses;
 *   - every reconstructed certificate kernel-checks (no hypotheses, bounded
 *     stamps, conclusion is the stacked implication, MP reaches the goal);
 *   - rational (denominator-clearing) equality systems work;
 *   - integer-cut (Chvatal-Gomory) cases keep the same outcome and cut path;
 *   - elimination stats (rank, pivots, fill-in, coefficient growth, timings)
 *     are recorded, and repeated queries reuse the cached equality basis.
 *)

open Hol_lib;;

let failures = ref 0;;
let checks = ref 0;;

let check name cond =
  incr checks;
  if cond then Printf.printf "OK %s\n%!" name
  else begin
    Printf.printf "FAIL %s\n%!" name;
    incr failures
  end;;

type stats = {
  s_attempts : int;
  s_ok : int;
  s_inconsistent : int;
  s_fallback : int;
  s_cache_hits : int;
  s_pivots : int;
  s_rank_sum : int;
  s_dependent_sum : int;
  s_fillin_sum : int;
  s_max_coeff_chars : int;
  s_elim_seconds : float;
  s_replay_seconds : float;
  s_lp_calls : int;
  s_lp_rows : int;
  s_lp_cols : int;
};;

let stats_snapshot () = {
  s_attempts = !cmr_stat_elim_attempts;
  s_ok = !cmr_stat_elim_ok;
  s_inconsistent = !cmr_stat_elim_inconsistent;
  s_fallback = !cmr_stat_elim_fallback;
  s_cache_hits = !cmr_stat_elim_cache_hits;
  s_pivots = !cmr_stat_elim_pivots;
  s_rank_sum = !cmr_stat_elim_rank_sum;
  s_dependent_sum = !cmr_stat_elim_dependent_sum;
  s_fillin_sum = !cmr_stat_elim_fillin_sum;
  s_max_coeff_chars = !cmr_stat_elim_max_coeff_chars;
  s_elim_seconds = !cmr_stat_elim_seconds;
  s_replay_seconds = !cmr_stat_elim_replay_seconds;
  s_lp_calls = !cmr_stat_lp_calls;
  s_lp_rows = !cmr_stat_lp_rows;
  s_lp_cols = !cmr_stat_lp_cols;
};;

let var name = mk_var(name, `:int`);;
let lit k = bridge_int_lit k;;
let le a b = BRIDGE_INT_LE a b;;
let eq a b = mk_eq(a,b);;
let i = Num.num_of_int;;

let starts_with p s =
  let n = String.length p in
  String.length s >= n && String.sub s 0 n = p;;

let run_cert ths goal =
  try (Some (cmr_linear_cert_prove ths goal), "")
  with Failure s -> (None, s)
     | e -> (None, "EXN:" ^ Printexc.to_string e);;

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

(* Run one system with elimination on and off; compare outcome and theorem. *)
let compare_case name ths goal expect_ok =
  cmr_stat_enabled := true;
  cmr_cert_eq_elim_enabled := true;
  cmr_stat_reset ();
  let t0 = Sys.time () in
  let (r_on, msg_on) = run_cert ths goal in
  let dt_on = Sys.time () -. t0 in
  let on_stats = stats_snapshot () in
  cmr_cert_eq_elim_enabled := false;
  cmr_stat_reset ();
  let t0 = Sys.time () in
  let (r_off, msg_off) = run_cert ths goal in
  let dt_off = Sys.time () -. t0 in
  let off_stats = stats_snapshot () in
  cmr_cert_eq_elim_enabled := true;
  Printf.printf
    "T11_148_2_CASE name=%s outcome=%s lp_on=%d lp_off=%d attempts=%d ok=%d inconsistent=%d fallback=%d cache_hits=%d pivots=%d rank_sum=%d dependent_sum=%d fillin_sum=%d max_coeff_chars=%d elim_seconds=%.6f replay_seconds=%.6f elapsed_on=%.6f elapsed_off=%.6f\n%!"
    name (if r_on <> None then "success" else "failure")
    on_stats.s_lp_calls off_stats.s_lp_calls
    on_stats.s_attempts on_stats.s_ok on_stats.s_inconsistent
    on_stats.s_fallback on_stats.s_cache_hits on_stats.s_pivots
    on_stats.s_rank_sum on_stats.s_dependent_sum on_stats.s_fillin_sum
    on_stats.s_max_coeff_chars on_stats.s_elim_seconds
    on_stats.s_replay_seconds dt_on dt_off;
  (match r_on, r_off with
   | Some th_on, Some th_off ->
       check (name ^ ": elimination and full solver both succeed")
         (expect_ok = true);
       check (name ^ ": same conclusion")
         (aconv (concl th_on) (concl th_off));
       check_cert (name ^ " (elim)") ths goal th_on;
       check_cert (name ^ " (full)") ths goal th_off
   | None, None ->
       check (name ^ ": elimination and full solver both refuse")
         (expect_ok = false);
       check (name ^ ": same refusal message") (msg_on = msg_off);
       check (name ^ ": refusal is NOMATCH")
         (starts_with "CMR_CERT_NOMATCH" msg_on)
   | Some _, None ->
       check (name ^ ": elimination succeeds but full solver refuses") false
   | None, Some _ ->
       check (name ^ ": full solver succeeds but elimination refuses") false);
  on_stats;;

(* --- 1. Feasible equality system ----------------------------------- *)

let () =
  let x = var "ex" and y = var "ey" in
  let ths = [ASSUME (eq x y); ASSUME (le (lit (i 0)) x)] in
  let goal = le (lit (i 0)) y in
  let st = compare_case "feasible_eq" ths goal true in
  check "feasible_eq: elimination path used and succeeded"
    (st.s_attempts > 0 && st.s_ok > 0);;

(* --- 2. Infeasible equality system (valid equality, goal not implied) *)

let () =
  let x = var "ix" and y = var "iy" in
  let ths = [ASSUME (eq x y); ASSUME (le (lit (i 0)) x)] in
  let goal = le y (lit (i 0)) in
  let st = compare_case "infeasible_eq" ths goal false in
  check "infeasible_eq: elimination attempted and fell back to full solver"
    (st.s_attempts > 0 && st.s_fallback > 0);;

(* --- 3. Dependent and degenerate equalities ------------------------ *)

let () =
  let x = var "dx" and y = var "dy" and z = var "dz" in
  let ths = [ASSUME (eq x y); ASSUME (eq y z); ASSUME (eq x z);
             ASSUME (le (lit (i 0)) x)] in
  let goal = le (lit (i 0)) z in
  let st = compare_case "dependent_eq" ths goal true in
  check "dependent_eq: rank 2, one dependent equality, success"
    (st.s_attempts > 0 && st.s_ok > 0 &&
     st.s_rank_sum = 2 && st.s_dependent_sum > 0);;

let () =
  let x = var "zx" in
  let ths = [ASSUME (eq (lit (i 0)) (lit (i 0)));
             ASSUME (le (lit (i 0)) x)] in
  let goal = le (lit (i 0)) x in
  let st = compare_case "zero_equality" ths goal true in
  check "zero_equality: no pivots, one dependent equality, success"
    (st.s_attempts > 0 && st.s_ok > 0 &&
     st.s_rank_sum = 0 && st.s_dependent_sum > 0);;

(* --- 4. Inconsistent equalities: fail-closed fallback --------------- *)

let () =
  let x = var "cx" and y = var "cy" in
  let ths = [ASSUME (eq x (lit (i 0))); ASSUME (eq x (lit (i 1)))] in
  let goal = le y (lit (i 0)) in
  let st = compare_case "inconsistent_eq" ths goal true in
  check "inconsistent_eq: detected inconsistency and fell back"
    (st.s_attempts > 0 && st.s_ok = 0 &&
     st.s_inconsistent > 0 && st.s_fallback > 0);;

(* --- 5. Rational equality with denominator clearing ---------------- *)

let () =
  let x = var "rx" and y = var "ry" in
  let two_x = mk_binop bridge_int_mul_tm (lit (i 2)) x in
  let ths = [ASSUME (eq two_x y); ASSUME (le y (lit (i 2)))] in
  let goal = le x (lit (i 1)) in
  let st = compare_case "rational_eq" ths goal true in
  check "rational_eq: elimination succeeded with rational multipliers"
    (st.s_attempts > 0 && st.s_ok > 0);;

(* --- 5b. Fill-in and coefficient-growth measurement ---------------- *)

let () =
  let x = var "fix" and y = var "fiy" and z = var "fiz" in
  let yz = mk_binop bridge_int_add_tm y z in
  let ths = [ASSUME (eq x yz); ASSUME (le (lit (i 0)) x)] in
  let goal = le (lit (i 0)) yz in
  let st = compare_case "fill_in_eq" ths goal true in
  check "fill_in_eq: elimination introduced fill-in and succeeded"
    (st.s_attempts > 0 && st.s_ok > 0 && st.s_fillin_sum > 0);;

let () =
  let x = var "gox" and y = var "goy" in
  let two_x = mk_binop bridge_int_mul_tm (lit (i 2)) x in
  let three_y = mk_binop bridge_int_mul_tm (lit (i 3)) y in
  let ths = [ASSUME (eq two_x three_y); ASSUME (le (lit (i 0)) x)] in
  let goal = le (lit (i 0)) y in
  let st = compare_case "coeff_growth_eq" ths goal true in
  check "coeff_growth_eq: rational pivot coefficient growth recorded"
    (st.s_attempts > 0 && st.s_ok > 0 && st.s_max_coeff_chars > 1);;

(* --- 6. Equality goals exercise two certificate directions --------- *)

let () =
  let x = var "gx" and y = var "gy" in
  let ths = [ASSUME (eq x y); ASSUME (le (lit (i 0)) x);
             ASSUME (le x (lit (i 0)))] in
  let goal = eq y (lit (i 0)) in
  let st = compare_case "equality_goal" ths goal true in
  check "equality_goal: elimination succeeded on both directions"
    (st.s_attempts >= 2 && st.s_ok >= 2);;

(* --- 7. Integer-cut cases unchanged -------------------------------- *)

let () =
  let x = var "kx" and y = var "ky" in
  let two_x = mk_binop bridge_int_mul_tm (lit (i 2)) x in
  let ths = [ASSUME (le two_x (lit (i 1)));
             ASSUME (le (lit (i 1)) two_x)] in
  let goal = le x y in
  let st = compare_case "cuts_no_eq" ths goal true in
  check "cuts_no_eq: base + cut LP solves (2) unchanged"
    (st.s_lp_calls = 2 && st.s_attempts = 0);;

let () =
  let x = var "qx" and y = var "qy" and u = var "qu" in
  let two_x = mk_binop bridge_int_mul_tm (lit (i 2)) x in
  let ths = [ASSUME (eq x u);
             ASSUME (le two_x (lit (i 1)));
             ASSUME (le (lit (i 1)) two_x)] in
  let goal = le u y in
  let st = compare_case "cuts_with_eq" ths goal true in
  check "cuts_with_eq: cut path reached (>=2 LP solves with elimination)"
    (st.s_attempts > 0 && st.s_lp_calls >= 2);;

(* --- 8. Batch timing before/after and basis-cache reuse ------------- *)

let () =
  let x = var "mx" and y = var "my" and z = var "mz" in
  let two_x = mk_binop bridge_int_mul_tm (lit (i 2)) x in
  let ths = [ASSUME (eq two_x y); ASSUME (eq y z);
             ASSUME (le (lit (i 0)) x); ASSUME (le z (lit (i 100)))] in
  let goal = le (lit (i 0)) z in
  let reps = 40 in
  cmr_stat_enabled := true;
  cmr_stat_reset ();
  cmr_cert_eq_basis_cache_clear ();
  cmr_cert_eq_elim_enabled := true;
  let t0 = Sys.time () in
  for _ = 1 to reps do
    let (r, _) = run_cert ths goal in
    if r = None then (Printf.printf "FAIL measure on refused\n%!"; incr failures)
  done;
  let dt_on = Sys.time () -. t0 in
  let on_stats = stats_snapshot () in
  cmr_cert_eq_elim_enabled := false;
  cmr_stat_reset ();
  let t0 = Sys.time () in
  for _ = 1 to reps do
    let (r, _) = run_cert ths goal in
    if r = None then (Printf.printf "FAIL measure off refused\n%!"; incr failures)
  done;
  let dt_off = Sys.time () -. t0 in
  let off_stats = stats_snapshot () in
  cmr_cert_eq_elim_enabled := true;
  Printf.printf
    "T11_148_2_MEASURE name=eq_batch reps=%d elapsed_on=%.6f elapsed_off=%.6f lp_on=%d lp_off=%d attempts=%d ok=%d cache_hits=%d pivots=%d rank_sum=%d dependent_sum=%d fillin_sum=%d max_coeff_chars=%d elim_seconds=%.6f replay_seconds=%.6f lp_rows_on=%d lp_cols_on=%d lp_rows_off=%d lp_cols_off=%d\n%!"
    reps dt_on dt_off on_stats.s_lp_calls off_stats.s_lp_calls
    on_stats.s_attempts on_stats.s_ok on_stats.s_cache_hits
    on_stats.s_pivots on_stats.s_rank_sum on_stats.s_dependent_sum
    on_stats.s_fillin_sum on_stats.s_max_coeff_chars
    on_stats.s_elim_seconds on_stats.s_replay_seconds
    on_stats.s_lp_rows on_stats.s_lp_cols
    off_stats.s_lp_rows off_stats.s_lp_cols;
  check "measure: elimination success on every repeated query"
    (on_stats.s_ok = on_stats.s_attempts && on_stats.s_attempts = reps);
  check "measure: basis cache reused on repeated identical contexts"
    (on_stats.s_cache_hits >= reps - 1);
  check "measure: elimination reduced the LP work vs full solver"
    (on_stats.s_lp_calls <= off_stats.s_lp_calls);;

Printf.printf "T11_148_2_EQ_ELIM_KERNEL checks=%d failures=%d\n%!"
  !checks !failures;;
