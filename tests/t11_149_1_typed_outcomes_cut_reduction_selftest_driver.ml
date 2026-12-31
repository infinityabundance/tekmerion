(* Driver for tests/t11_149_1_typed_outcomes_cut_reduction_selftest.sh.
 *
 * The shell script prepends tests/bridge_cmul_cert_shim.ml and the block
 * between BEGIN/END CMR_CERT_STANDALONE in tools/bridge_cmul.ml, so every
 * assertion runs inside the real HOL Light kernel.  All terms are abstract
 * variables and small constants; no task, register, modulus or atom name
 * appears.  Checks:
 *   - typed LP outcomes: certificate found, completed Phase-I rational
 *     infeasibility with an exact Farkas dual, and inconclusive (iteration
 *     budget / structural mismatch) are distinct;
 *   - reduced rational infeasibility skips the redundant full rational solve
 *     (LP call count and the full-solve-skipped counter);
 *   - reduced integer-cut certificates are reconstructed and kernel-checked;
 *   - dependent and inconsistent equalities take deterministic fallbacks;
 *   - rational countermodels are extracted, lifted and validated against the
 *     original equalities, inequalities and negated goal (never treated as
 *     integer non-entailment);
 *   - diagnostic elimination quantities are not computed when detailed stats
 *     are disabled;
 *   - reduced inequality premises/provenance are reused across repeated
 *     queries with an unchanged context and only a changed negated goal, and
 *     cache keys distinguish changed contexts.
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
  s_lp_calls : int;
  s_rat_infeasible : int;
  s_full_skipped : int;
  s_elim_inconclusive : int;
  s_prem_hits : int;
  s_prem_misses : int;
  s_diag_work : int;
  s_cm_checked : int;
  s_cm_valid : int;
  s_cm_invalid : int;
  s_cut_reduced : int;
  s_cut_fallback : int;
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
  s_lp_calls = !cmr_stat_lp_calls;
  s_rat_infeasible = !cmr_stat_elim_rat_infeasible;
  s_full_skipped = !cmr_stat_elim_full_skipped;
  s_elim_inconclusive = !cmr_stat_elim_inconclusive;
  s_prem_hits = !cmr_stat_elim_prem_cache_hits;
  s_prem_misses = !cmr_stat_elim_prem_cache_misses;
  s_diag_work = !cmr_stat_elim_diag_work;
  s_cm_checked = !cmr_stat_elim_cm_checked;
  s_cm_valid = !cmr_stat_elim_cm_valid;
  s_cm_invalid = !cmr_stat_elim_cm_invalid;
  s_cut_reduced = !cmr_stat_elim_cut_reduced;
  s_cut_fallback = !cmr_stat_elim_cut_full_fallback;
};;

let var name = mk_var(name, `:int`);;
let lit k = bridge_int_lit k;;
let le a b = BRIDGE_INT_LE a b;;
let eq a b = mk_eq(a,b);;
let i = Num.num_of_int;;
let n k = Num.num_of_int k;;

let starts_with p s =
  let len = String.length p in
  String.length s >= len && String.sub s 0 len = p;;

let contains sub s =
  let n1 = String.length sub and n2 = String.length s in
  if n1 = 0 then true
  else if n1 > n2 then false
  else begin
    let found = ref false in
    for k = 0 to n2 - n1 do
      if not !found && String.sub s k n1 = sub then found := true
    done;
    !found
  end;;

let run_cert ths goal =
  try (Some (cmr_linear_cert_prove ths goal), "")
  with Failure s -> (None, s);;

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

let lemma a b = `!G:int. ~(&0 <= --G - &1) <=> (&0 <= G)`;;

(* ------------------------------------------------------------------------- *)
(* 1. Typed LP outcomes                                                      *)
(* ------------------------------------------------------------------------- *)

let num_matrix rows =
  Array.of_list (List.map (fun r ->
      Array.of_list (List.map n r)) rows);;
let num_vec xs = Array.of_list (List.map n xs);;

let lp_tag (tag, _, _) = tag;;
let lp_arr (_, a, _) = a;;
let lp_msg (_, _, m) = m;;

let dual_checks matrix rhs eta =
  let m = Array.length matrix and nc = Array.length matrix.(0) in
  let aok = ref true in
  for j = 0 to nc - 1 do
    let s = ref cmr_zero in
    for r = 0 to m - 1 do
      s := Num.add_num !s (Num.mult_num eta.(r) matrix.(r).(j))
    done;
    if Num.lt_num !s cmr_zero then aok := false
  done;
  let bs = ref cmr_zero in
  for r = 0 to m - 1 do
    bs := Num.add_num !bs (Num.mult_num eta.(r) rhs.(r))
  done;
  !aok && Num.lt_num !bs cmr_zero;;

let () =
  let nc = 2 in
  let m1 = num_matrix [[1; 1]] and r1 = num_vec [2] in
  let res1 = cmr_cert_lp_typed m1 r1 nc in
  check "typed feasible: tag" (lp_tag res1 = "feasible");
  let z1 = lp_arr res1 in
  check "typed feasible: length" (Array.length z1 = nc);
  check "typed feasible: nonnegative"
    (Array.fold_left (fun ok v -> ok && Num.le_num cmr_zero v) true z1);
  let prim_ok = ref true in
  for r = 0 to 0 do
    let s = ref cmr_zero in
    for j = 0 to nc - 1 do
      s := Num.add_num !s (Num.mult_num m1.(r).(j) z1.(j))
    done;
    if not (Num.eq_num !s r1.(r)) then prim_ok := false
  done;
  check "typed feasible: primal replay" !prim_ok;
  check "legacy feasible interface preserved"
    (match cmr_cert_lp_feasible m1 r1 nc with Some _ -> true | None -> false);

  let m2 = num_matrix [[1; 1]] and r2 = num_vec [-1] in
  let res2 = cmr_cert_lp_typed m2 r2 nc in
  check "typed infeasible: tag" (lp_tag res2 = "infeasible");
  let eta2 = lp_arr res2 in
  check "typed infeasible: dual length" (Array.length eta2 = 1);
  check "typed infeasible: Farkas dual replays"
    (dual_checks m2 r2 eta2);
  check "legacy infeasible interface preserved"
    (cmr_cert_lp_feasible m2 r2 nc = None);

  let m3 = num_matrix [[1; 0]; [1; 0]] and r3 = num_vec [1; 2] in
  let res3 = cmr_cert_lp_typed m3 r3 nc in
  check "typed infeasible conflicting: tag" (lp_tag res3 = "infeasible");
  check "typed infeasible conflicting: Farkas dual replays"
    (dual_checks m3 r3 (lp_arr res3));

  let saved_budget = !cmr_cert_lp_max_iterations in
  cmr_cert_lp_max_iterations := 0;
  let m4 = num_matrix [[-1; 1]] and r4 = num_vec [1] in
  let res4 = cmr_cert_lp_typed m4 r4 nc in
  check "typed budget: inconclusive tag" (lp_tag res4 = "inconclusive");
  check "typed budget: message is exhaustion"
    (contains "budget" (lp_msg res4));
  cmr_cert_lp_max_iterations := saved_budget;
  let m5 = num_matrix [[1]] and r5 = num_vec [1; 2] in
  let res5 = cmr_cert_lp_typed m5 r5 1 in
  check "typed mismatch: inconclusive tag" (lp_tag res5 = "inconclusive");
  check "typed mismatch: message is structural"
    (contains "mismatch" (lp_msg res5));;

(* ------------------------------------------------------------------------- *)
(* 2. Reduced rational infeasibility skips the full rational solve           *)
(* ------------------------------------------------------------------------- *)

let () =
  let x = var "aex" and y = var "aey" in
  let ths = [ASSUME (eq x y); ASSUME (le (lit (i 0)) x)] in
  let goal = le y (lit (i 0)) in
  cmr_stat_enabled := true;
  cmr_elim_stats_enabled := false;
  cmr_cert_eq_elim_enabled := true;
  cmr_stat_reset ();
  cmr_cert_eq_basis_cache_clear ();
  let (r_on, msg_on) = run_cert ths goal in
  let on = stats_snapshot () in
  let (r_off, msg_off) =
    (cmr_cert_eq_elim_enabled := false;
     cmr_stat_reset ();
     let res = run_cert ths goal in
     cmr_cert_eq_elim_enabled := true;
     res) in
  let off = stats_snapshot () in
  Printf.printf
    "T11_149_1_CASE name=skip_redundant_full outcome=%s lp_on=%d lp_off=%d rat_inf=%d full_skipped=%d fallback=%d cm_checked=%d cm_valid=%d cm_invalid=%d\n%!"
    (if r_on <> None then "success" else "failure")
    on.s_lp_calls off.s_lp_calls on.s_rat_infeasible on.s_full_skipped
    on.s_fallback on.s_cm_checked on.s_cm_valid on.s_cm_invalid;
  check "skip: elimination refuses" (r_on = None);
  check "skip: same refusal as full solver" (msg_on = msg_off);
  check "skip: refusal is NOMATCH" (starts_with "CMR_CERT_NOMATCH" msg_on);
  check "skip: reduced infeasible classified" (on.s_rat_infeasible >= 1);
  check "skip: full rational solve skipped" (on.s_full_skipped >= 1);
  check "skip: exactly one LP solve with elimination" (on.s_lp_calls = 1);
  check "skip: full solver also one LP solve" (off.s_lp_calls = 1);
  check "skip: countermodel validated"
    (on.s_cm_checked >= 1 && on.s_cm_valid >= 1 && on.s_cm_invalid = 0);;

(* ------------------------------------------------------------------------- *)
(* 3. Reduced integer-cut certificate reconstruction (kernel-checked)        *)
(* ------------------------------------------------------------------------- *)

let () =
  let x = var "cux" and y = var "cuy" and u = var "cuu" in
  let two_x = mk_binop bridge_int_mul_tm (lit (i 2)) x in
  let ths = [ASSUME (eq x u);
             ASSUME (le two_x (lit (i 1)));
             ASSUME (le (lit (i 1)) two_x)] in
  let goal = le u y in
  cmr_stat_enabled := true;
  cmr_elim_stats_enabled := false;
  cmr_cert_eq_elim_enabled := true;
  cmr_stat_reset ();
  cmr_cert_eq_basis_cache_clear ();
  let (r_on, _) = run_cert ths goal in
  let on = stats_snapshot () in
  cmr_cert_eq_elim_enabled := false;
  cmr_stat_reset ();
  let (r_off, _) = run_cert ths goal in
  let off = stats_snapshot () in
  cmr_cert_eq_elim_enabled := true;
  Printf.printf
    "T11_149_1_CASE name=cuts_reduced outcome=%s lp_on=%d lp_off=%d cut_reduced=%d cut_fallback=%d rat_inf=%d full_skipped=%d cm_checked=%d cm_valid=%d cm_invalid=%d\n%!"
    (if r_on <> None then "success" else "failure")
    on.s_lp_calls off.s_lp_calls on.s_cut_reduced on.s_cut_fallback
    on.s_rat_infeasible on.s_full_skipped on.s_cm_checked on.s_cm_valid
    on.s_cm_invalid;
  (match r_on with
   | Some th -> check_cert "cuts_reduced (elim)" ths goal th
   | None -> check "cuts_reduced (elim): certificate" false);
  (match r_off with
   | Some th -> check_cert "cuts_reduced (full)" ths goal th
   | None -> check "cuts_reduced (full): certificate" false);
  (match r_on, r_off with
   | Some a, Some b ->
       check "cuts_reduced: same conclusion" (aconv (concl a) (concl b))
   | _ -> check "cuts_reduced: both succeed" false);
  check "cuts_reduced: reduced cut LP reached" (on.s_cut_reduced >= 1);
  check "cuts_reduced: no full cut fallback" (on.s_cut_fallback = 0);
  check "cuts_reduced: base rational infeasibility skipped full solve"
    (on.s_rat_infeasible >= 1 && on.s_full_skipped >= 1);
  check "cuts_reduced: two LP calls with elimination"
    (on.s_lp_calls = 2 && off.s_lp_calls = 2);
  check "cuts_reduced: rational countermodels validated"
    (on.s_cm_checked >= 1 && on.s_cm_valid >= 1 && on.s_cm_invalid = 0);;

(* ------------------------------------------------------------------------- *)
(* 4. Dependent / inconsistent equality fallbacks                            *)
(* ------------------------------------------------------------------------- *)

let () =
  let x = var "dx" and y = var "dy" and z = var "dz" in
  let ths = [ASSUME (eq x y); ASSUME (eq y z); ASSUME (eq x z);
             ASSUME (le (lit (i 0)) x)] in
  let goal = le (lit (i 0)) z in
  cmr_stat_enabled := true;
  cmr_elim_stats_enabled := false;
  cmr_cert_eq_elim_enabled := true;
  cmr_stat_reset ();
  cmr_cert_eq_basis_cache_clear ();
  let (r, _) = run_cert ths goal in
  let st = stats_snapshot () in
  Printf.printf
    "T11_149_1_CASE name=dependent_eq outcome=%s lp=%d rank_sum=%d dependent_sum=%d\n%!"
    (if r <> None then "success" else "failure")
    st.s_lp_calls st.s_rank_sum st.s_dependent_sum;
  (match r with
   | Some th -> check_cert "dependent_eq" ths goal th
   | None -> check "dependent_eq: certificate" false);
  check "dependent_eq: rank/dependent recorded"
    (st.s_rank_sum = 2 && st.s_dependent_sum >= 1 && st.s_lp_calls = 1);;

let () =
  let x = var "ix" and y = var "iy" in
  let ths = [ASSUME (eq x (lit (i 0))); ASSUME (eq x (lit (i 1)))] in
  let goal = le y (lit (i 0)) in
  cmr_stat_enabled := true;
  cmr_elim_stats_enabled := false;
  cmr_cert_eq_elim_enabled := true;
  cmr_stat_reset ();
  cmr_cert_eq_basis_cache_clear ();
  let (r, _) = run_cert ths goal in
  let st = stats_snapshot () in
  Printf.printf
    "T11_149_1_CASE name=inconsistent_eq outcome=%s lp=%d inconsistent=%d fallback=%d\n%!"
    (if r <> None then "success" else "failure")
    st.s_lp_calls st.s_inconsistent st.s_fallback;
  (match r with
   | Some th -> check_cert "inconsistent_eq" ths goal th
   | None -> check "inconsistent_eq: certificate" false);
  check "inconsistent_eq: detected and full-solver fallback"
    (st.s_inconsistent >= 1 && st.s_fallback >= 1 && st.s_lp_calls = 1);;

(* ------------------------------------------------------------------------- *)
(* 5. Gated diagnostic-only computations                                      *)
(* ------------------------------------------------------------------------- *)

let () =
  let x = var "gx" and y = var "gy" and z = var "gz" in
  let yz = mk_binop bridge_int_add_tm y z in
  let ths = [ASSUME (eq x yz); ASSUME (le (lit (i 0)) x)] in
  let goal = le (lit (i 0)) yz in
  let saved = !cmr_elim_stats_enabled in
  cmr_stat_enabled := true;
  cmr_cert_eq_elim_enabled := true;
  cmr_elim_stats_enabled := false;
  cmr_stat_reset ();
  cmr_cert_eq_basis_cache_clear ();
  let (r_off, _) = run_cert ths goal in
  let off = stats_snapshot () in
  cmr_elim_stats_enabled := true;
  cmr_stat_reset ();
  cmr_cert_eq_basis_cache_clear ();
  let (r_on, _) = run_cert ths goal in
  let on = stats_snapshot () in
  cmr_elim_stats_enabled := saved;
  Printf.printf
    "T11_149_1_MEASURE name=gated_diag diag_off=%d diag_on=%d fillin_off=%d fillin_on=%d maxchars_off=%d maxchars_on=%d ok_on=%d\n%!"
    off.s_diag_work on.s_diag_work off.s_fillin_sum on.s_fillin_sum
    off.s_max_coeff_chars on.s_max_coeff_chars on.s_ok;
  check "gated_diag: both outcomes success"
    (r_off <> None && r_on <> None);
  (match r_on with
   | Some th -> check_cert "gated_diag (on)" ths goal th
   | None -> check "gated_diag (on): certificate" false);
  check "gated_diag: no diagnostic work when detailed stats disabled"
    (off.s_diag_work = 0 && off.s_fillin_sum = 0 &&
     off.s_max_coeff_chars = 0);
  check "gated_diag: diagnostics computed when detailed stats enabled"
    (on.s_diag_work > 0 && on.s_fillin_sum > 0 &&
     on.s_max_coeff_chars >= 1 && on.s_ok >= 1);;

(* ------------------------------------------------------------------------- *)
(* 6. Amortised reduced premise bundles across goal-only changes             *)
(* ------------------------------------------------------------------------- *)

let () =
  let x = var "px" and y = var "py" and z = var "pz" in
  let two_x = mk_binop bridge_int_mul_tm (lit (i 2)) x in
  let ths = [ASSUME (eq two_x y); ASSUME (eq y z);
             ASSUME (le (lit (i 0)) x); ASSUME (le z (lit (i 100)))] in
  let goal_a = le (lit (i 0)) z in
  let goal_b = le (lit (i 0)) y in
  let ths_changed = ths @ [ASSUME (le z (lit (i 50)))] in
  cmr_stat_enabled := true;
  cmr_elim_stats_enabled := false;
  cmr_cert_eq_elim_enabled := true;
  (* baselines with elimination off *)
  cmr_cert_eq_elim_enabled := false;
  let (ra_off, _) = run_cert ths goal_a in
  let (rb_off, _) = run_cert ths goal_b in
  let (rc_off, _) = run_cert ths_changed goal_a in
  cmr_cert_eq_elim_enabled := true;
  cmr_stat_reset ();
  cmr_cert_eq_basis_cache_clear ();
  let reps = 24 in
  let all_ok = ref true in
  for k = 1 to reps do
    let g = if k mod 2 = 0 then goal_a else goal_b in
    let (r, _) = run_cert ths g in
    if r = None then all_ok := false
  done;
  let st = stats_snapshot () in
  let (ra_on, _) = run_cert ths goal_a in
  let (rc_on, _) = run_cert ths_changed goal_a in
  let st2 = stats_snapshot () in
  Printf.printf
    "T11_149_1_MEASURE name=prem_cache reps=%d attempts=%d ok=%d prem_hits=%d prem_misses=%d basis_cache_hits=%d lp_calls=%d\n%!"
    reps st.s_attempts st.s_ok st.s_prem_hits st.s_prem_misses
    st.s_cache_hits st.s_lp_calls;
  check "prem_cache: all repeated goal-only queries succeed" !all_ok;
  check "prem_cache: context reduced once, reused across goal changes"
    (st.s_prem_misses = 1 && st.s_prem_hits >= reps - 1);
  check "prem_cache: repeated goal outcomes match full solver"
    ((ra_on <> None) = (ra_off <> None) &&
     (rb_off <> None) && (ra_on <> None) &&
     (match ra_on, ra_off with
      | Some a, Some b -> aconv (concl a) (concl b)
      | _ -> false));
  check "prem_cache: changed context is a cache miss and matches full solver"
    (st2.s_prem_misses = 2 &&
     (rc_on <> None) = (rc_off <> None) &&
     (match rc_on, rc_off with
      | Some a, Some b -> aconv (concl a) (concl b)
      | _ -> (rc_on = None && rc_off = None)));;

(* ------------------------------------------------------------------------- *)
(* 7. Inconclusive is not misclassified as rational infeasibility            *)
(* ------------------------------------------------------------------------- *)

let () =
  let x = var "bx" and y = var "by" in
  let ths = [ASSUME (eq x y); ASSUME (le (lit (i 0)) x)] in
  let goal = le (lit (i 0)) y in
  let saved_budget = !cmr_cert_lp_max_iterations in
  cmr_stat_enabled := true;
  cmr_elim_stats_enabled := false;
  cmr_cert_eq_elim_enabled := true;
  cmr_stat_reset ();
  cmr_cert_eq_basis_cache_clear ();
  cmr_cert_lp_max_iterations := 0;
  let (r_inc, msg_inc) = run_cert ths goal in
  let st = stats_snapshot () in
  cmr_cert_lp_max_iterations := saved_budget;
  let (r_ok, _) = run_cert ths goal in
  Printf.printf
    "T11_149_1_CASE name=inconclusive outcome=%s msg_budget=%d elim_inconclusive=%d full_skipped=%d restored=%s\n%!"
    (if r_inc <> None then "success" else "failure")
    (if contains "budget" msg_inc then 1 else 0)
    st.s_elim_inconclusive st.s_full_skipped
    (if r_ok <> None then "success" else "failure");
  check "inconclusive: budget failure is not a success" (r_inc = None);
  check "inconclusive: message reports exhaustion, not NOMATCH"
    (contains "budget" msg_inc &&
     not (starts_with "CMR_CERT_NOMATCH" msg_inc));
  check "inconclusive: classified as inconclusive, full solve not skipped"
    (st.s_elim_inconclusive >= 1 && st.s_full_skipped = 0);
  check "inconclusive: restored budget succeeds"
    (r_ok <> None);;

Printf.printf "T11_149_1_TYPED_KERNEL checks=%d failures=%d\n%!"
  !checks !failures;;
