(* Driver for tests/t11_149_2_goal_directed_branch_selftest.sh.
 *
 * The shell script prepends tests/bridge_cmul_cert_shim.ml and the block
 * between BEGIN/END CMR_QUOT_STANDALONE in tools/bridge_cmul.ml, so every
 * assertion runs inside the real HOL Light kernel.  All terms are abstract
 * variables, generic widths and small constants; no task, register, modulus or
 * atom name appears.
 *
 * Checks:
 *   (a) closure-first succeeds when the entered context is already sufficient
 *       without any endpoint forcing query;
 *   (b) when closure is not yet possible, only the targeted residual atom is
 *       queried, the derived endpoint fact is kernel-checked, and the closing
 *       theorem and updated bounds kernel-check;
 *   (c) when the bounded goal-directed attempt cannot close, the driver
 *       returns FALLBACK without a theorem and the legacy route from the same
 *       initial context reproduces the kernel-checked result;
 *   (d) deterministic caps on forcing queries and closure attempts, replay
 *       determinism, and the TEKMERION_CMR_GOAL toggle behaviour.
 *)

open Hol_lib;;

let failures = ref 0;;
let checks = ref 0;;

let ok name cond =
  incr checks;
  if cond then Printf.printf "OK %s\n%!" name
  else begin
    Printf.printf "FAIL %s\n%!" name;
    incr failures
  end;;

let stamp_ok th = List.for_all (fun s -> List.mem s [1;2;3]) (stamp_of th);;

let num = Num.num_of_int;;
let lit = bridge_int_lit;;
let le a b = BRIDGE_INT_LE a b;;
let eq_tm a b = mk_eq(a,b);;

let gx = mk_var("gx", `:int`);;
let gy = mk_var("gy", `:int`);;

let lf_of th =
  match cmr_q_lf_row_of_thm th with
  | Some f -> f
  | None -> failwith "t11_149_2: linear form expected";;

(* Kernel-check a goal from the row theorems using the standalone prover. *)
let close_from_rows rows goal =
  let ths = List.map fst rows in
  try
    Some (cmr_q_mp_prove_with cmr_q_default_prove_imps
            "t11_149_2_close" ths goal)
  with Failure _ -> None;;

let thm_ok th goal allowed_hyps =
  stamp_ok th && aconv (concl th) goal &&
  List.for_all (fun h -> List.exists (aconv h) allowed_hyps) (hyp th);;

let hyp_subset allowed th =
  List.for_all (fun h -> List.exists (aconv h) allowed) (hyp th);;

(* ------------------------------------------------------------------------- *)
(* (a) Closure-first succeeds without forcing                                *)
(* ------------------------------------------------------------------------- *)

let () =
  let goal = eq_tm gx (lit (num 5)) in
  let h_row = ASSUME goal in
  let rows0 = [(h_row, lf_of h_row)] in
  let tbl0 = cmr_q_goal_tbl_set_eq [] gx (num 5) h_row in
  let force_calls = ref 0 in
  let target_atoms st = [gy; gx] in
  let order_bad (rows,extra,b,f) bad =
    cmr_q_goal_order_bad [gx; gy] b bad in
  let endpoint_values (rows,extra,b,f) a =
    cmr_q_goal_endpoint_values b a in
  let prove_eq st a v = incr force_calls; None in
  let add_forced st a v th = st in
  let try_close (rows,extra,b,f) =
    match close_from_rows rows goal with
    | Some th -> Some(th, "ROW_CLOSE")
    | None -> None in
  let (status, st, clo_att, queries, close_opt) =
    cmr_q_goal_branch_drive
      ~target_atoms ~order_bad ~endpoint_values ~prove_eq
      ~add_forced ~try_close
      (rows0, [], tbl0, []) in
  ok "goal: closure-first status and counts"
    (status = "CLOSED_INITIAL" && queries = 0 && clo_att = 1 &&
     !force_calls = 0);
  let close_ok = match close_opt with
    | Some(th, reason) ->
        reason = "ROW_CLOSE" && thm_ok th goal [goal] &&
        (ignore st; true)
    | None -> false in
  ok "goal: closure-first result kernel-checked" close_ok;
  (* Bounds produced by cmr_q_goal_tbl_set_eq itself kernel-check. *)
  let (lo_opt, hi_opt) = cmr_q_bnd_find tbl0 gx in
  let bounds_ok = match lo_opt, hi_opt with
    | Some(lv, lth), Some(hv, hth) ->
        Num.eq_num lv (num 5) && Num.eq_num hv (num 5) &&
        thm_ok lth (le (lit (num 5)) gx) [goal] &&
        thm_ok hth (le gx (lit (num 5))) [goal]
    | _ -> false in
  ok "goal: derived bounds kernel-check" bounds_ok;;

(* ------------------------------------------------------------------------- *)
(* (b) Missing facts derived targetedly and kernel-checked                   *)
(* ------------------------------------------------------------------------- *)

let () =
  let goal = eq_tm gx (lit (num 5)) in
  let h_force = ASSUME goal in
  let hy_lo = ASSUME (le (lit (num 1)) gy) in
  let hy_hi = ASSUME (le gy (lit (num 9))) in
  let tbl_x = cmr_q_goal_tbl_set_eq [] gx (num 5) h_force in
  let tbl0 = cmr_q_bnd_set tbl_x gy
      (Some(num 1, hy_lo), Some(num 9, hy_hi)) in
  let goal_seen rows =
    List.exists (fun (th,_) -> aconv (concl th) goal) rows in
  let target_atoms (rows,extra,b,f) =
    if goal_seen rows then [] else [gy; gx] in
  let order_bad (rows,extra,b,f) bad =
    cmr_q_goal_order_bad [gx; gy] b bad in
  let endpoint_values (rows,extra,b,f) a =
    cmr_q_goal_endpoint_values b a in
  let queried = ref [] in
  let prove_eq st a v =
    queried := !queried @ [(a, v)];
    if aconv a gx && Num.eq_num v (num 5) then Some h_force else None in
  let add_forced (rows, extra, b, f) a v th =
    (cmr_q_goal_add_forced rows a v th, extra,
     cmr_q_goal_tbl_set_eq b a v th, f @ [(a, v, th)]) in
  let try_close (rows,extra,b,f) =
    match close_from_rows rows goal with
    | Some th -> Some(th, "DERIVED_CLOSE")
    | None -> None in
  let (status, (rows', _, tbl', forced'), clo_att, queries, close_opt) =
    cmr_q_goal_branch_drive
      ~target_atoms ~order_bad ~endpoint_values ~prove_eq
      ~add_forced ~try_close
      ([], [], tbl0, []) in
  let queried_ok = match !queried with
    | [(a, v)] -> aconv a gx && Num.eq_num v (num 5)
    | _ -> false in
  ok "goal: targeted derivation succeeds after one query"
    (status = "CLOSED_DERIVED" && queries = 1 && clo_att = 2 &&
     queried_ok);
  ok "goal: derived forced equality kernel-checked"
    (List.length forced' = 1 &&
     (match forced' with
      | [(a, v, th)] ->
          aconv a gx && Num.eq_num v (num 5) &&
          thm_ok th goal [goal] && List.length rows' = 1
      | _ -> false));
  let close_ok = match close_opt with
    | Some(th, reason) ->
        reason = "DERIVED_CLOSE" && thm_ok th goal [goal]
    | None -> false in
  ok "goal: targeted closure theorem kernel-checked" close_ok;
  (match close_opt with
   | Some(goal_th, _) ->
       let legacy_th = match close_from_rows [(h_force, lf_of h_force)] goal with
         | Some th -> th
         | None -> failwith "t11_149_2: legacy comparison closure failed" in
       ok "goal: same final theorem form as the existing route"
         (aconv (concl goal_th) (concl legacy_th) &&
          List.for_all (fun h -> List.exists (aconv h) (hyp legacy_th)) (hyp goal_th) &&
          List.for_all (fun h -> List.exists (aconv h) (hyp goal_th)) (hyp legacy_th))
   | None -> ok "goal: same final theorem form as the existing route" false);
  ok "goal: updated bound table kernel-checked"
    (let (lo, hi) = cmr_q_bnd_find tbl' gx in
     match lo, hi with
     | Some(v, lth), Some(w, hth) ->
         Num.eq_num v (num 5) && Num.eq_num w (num 5) &&
         hyp_subset [goal] lth && hyp_subset [goal] hth &&
         stamp_ok lth && stamp_ok hth
     | _ -> false);;

(* ------------------------------------------------------------------------- *)
(* (c) Fallback reproduces the legacy result when goal-directed fails       *)
(* ------------------------------------------------------------------------- *)

let () =
  let goal = eq_tm gx (lit (num 7)) in
  let h_legacy = ASSUME goal in
  let tbl0 = cmr_q_goal_tbl_set_eq [] gx (num 7) h_legacy in
  let target_atoms st = [gx] in
  let order_bad (rows,extra,b,f) bad =
    cmr_q_goal_order_bad [gx] b bad in
  let endpoint_values (rows,extra,b,f) a =
    cmr_q_goal_endpoint_values b a in
  let queries_seen = ref 0 in
  let prove_eq st a v = incr queries_seen; None in
  let add_forced st a v th = st in
  let try_close (rows,extra,b,f) =
    match close_from_rows rows goal with
    | Some th -> Some(th, "ROW_CLOSE")
    | None -> None in
  let (status, st, clo_att, queries, close_opt) =
    cmr_q_goal_branch_drive
      ~target_atoms ~order_bad ~endpoint_values ~prove_eq
      ~add_forced ~try_close
      ([], [], tbl0, []) in
  ok "fallback: goal-directed attempt reports FALLBACK"
    (status = "FALLBACK" && queries = 1 && clo_att = 1 &&
     !queries_seen = 1 &&
     (match close_opt with None -> true | Some _ -> false));
  let legacy_close () =
    match close_from_rows [(h_legacy, lf_of h_legacy)] goal with
    | Some th -> th
    | None -> failwith "t11_149_2: legacy closure failed" in
  let th1 = legacy_close () in
  let th2 = legacy_close () in
  ok "fallback: legacy route reproduces kernel-checked result"
    (thm_ok th1 goal [goal] && thm_ok th2 goal [goal] &&
     aconv (concl th1) (concl th2) && hyp th1 = hyp th2);;

(* ------------------------------------------------------------------------- *)
(* (d) Deterministic caps, replay determinism and toggle behaviour          *)
(* ------------------------------------------------------------------------- *)

let () =
  let parse_ok =
    cmr_q_goal_enabled_of_string "legacy" = false &&
    cmr_q_goal_enabled_of_string "off" = false &&
    cmr_q_goal_enabled_of_string "0" = false &&
    cmr_q_goal_enabled_of_string "false" = false &&
    cmr_q_goal_enabled_of_string "ondemand" = true &&
    cmr_q_goal_enabled_of_string "on" = true &&
    cmr_q_goal_enabled_of_string "1" = true in
  ok "toggle: parser recognises legacy/off and ondemand/on" parse_ok;
  let env_val name = try Some(Sys.getenv name) with Not_found -> None in
  let expect_on = match env_val "TEKMERION_CMR_GOALDIRECT" with
    | Some s -> cmr_q_goal_enabled_of_string s
    | None -> (match env_val "TEKMERION_CMR_GOAL" with
        | Some s -> cmr_q_goal_enabled_of_string s
        | None -> true) in
  ok "toggle: module mode matches TEKMERION_CMR_GOALDIRECT/GOAL"
    ((!cmr_q_goal_enabled) = expect_on &&
     cmr_q_goal_name () = (if expect_on then "ondemand" else "legacy") &&
     cmr_q_goal_env_string () =
       (match env_val "TEKMERION_CMR_GOALDIRECT" with
        | Some s -> s
        | None -> (match env_val "TEKMERION_CMR_GOAL" with
            | Some s -> s
            | None -> "ondemand")));
  ok "caps: deterministic constants are positive"
    (cmr_q_goal_force_cap > 0 && cmr_q_goal_closure_cap >= 1);

  let goal_x = eq_tm gx (lit (num 5)) in
  let goal_fail = eq_tm gy (lit (num 3)) in
  let h_force = ASSUME goal_x in
  let tbl0 = cmr_q_goal_tbl_set_eq [] gx (num 5) h_force in
  let target_atoms st = [gx] in
  let order_bad (rows,extra,b,f) bad =
    cmr_q_goal_order_bad [gx] b bad in
  let endpoint_values (rows,extra,b,f) a =
    cmr_q_goal_endpoint_values b a in
  let prove_eq st a v = Some h_force in
  let add_forced (rows, extra, b, f) a v th =
    (cmr_q_goal_add_forced rows a v th, extra,
     cmr_q_goal_tbl_set_eq b a v th, f @ [(a, v, th)]) in
  let try_close (rows,extra,b,f) =
    match close_from_rows rows goal_fail with
    | Some th -> Some(th, "ROW_CLOSE")
    | None -> None in
  let run_capped mf mc =
    cmr_q_goal_branch_drive ~max_force:mf ~max_closures:mc
      ~target_atoms ~order_bad ~endpoint_values ~prove_eq
      ~add_forced ~try_close
      ([], [], tbl0, []) in
  let (st1, st1_state, cl1, q1, co1) = run_capped 2 10 in
  ok "cap: forcing-query cap bounds endpoint queries"
    (st1 = "FALLBACK" && q1 = 2 && cl1 = 3 &&
     (match co1 with None -> true | Some _ -> false) &&
     List.length (let (_,_,_,f) = st1_state in f) = 2);
  let (st2, _, cl2, q2, co2) = run_capped 10 2 in
  ok "cap: closure-attempt cap bounds closure attempts"
    (st2 = "FALLBACK" && q2 = 1 && cl2 = 2 &&
     (match co2 with None -> true | Some _ -> false));
  (* Replay determinism at a fixed cap. *)
  let (st3, _, cl3, q3, _) = run_capped 2 10 in
  ok "cap: deterministic replay"
    (st3 = st1 && cl3 = cl1 && q3 = q1);

  (* Endpoint value cap: two distinct endpoint values, cap one. *)
  let h_lo = ASSUME (le (lit (num 5)) gx) in
  let h_hi = ASSUME (le gx (lit (num 6))) in
  let tbl_multi = cmr_q_bnd_set [] gx
      (Some(num 5, h_lo), Some(num 6, h_hi)) in
  let tried = ref [] in
  let prove_none st a v = tried := !tried @ [(a, v)]; None in
  let (st4, _, cl4, q4, co4) =
    cmr_q_goal_branch_drive ~max_force:1 ~max_closures:4
      ~target_atoms ~order_bad ~endpoint_values ~prove_eq:prove_none
      ~add_forced ~try_close
      ([], [], tbl_multi, []) in
  let tried_ok = match !tried with
    | [(a, v)] -> aconv a gx && Num.eq_num v (num 5)
    | _ -> false in
  ok "cap: endpoint query list respects remaining cap"
    (st4 = "FALLBACK" && q4 = 1 && cl4 = 1 && tried_ok &&
     (match co4 with None -> true | Some _ -> false));;

(* Instrumentation helpers are present and debug-gated. *)
let () =
  cmr_q_attr_reset ();
  ok "attrib: reset clears counters"
    (!cmr_q_attr_branch_contexts = 0 && !cmr_q_attr_repeated_contexts = 0 &&
     !cmr_q_attr_endpoint_queries = 0 && !cmr_q_attr_goal_calls = 0 &&
     !cmr_q_attr_endpoint_query_s = 0.0 && !cmr_q_attr_closure_s = 0.0);
  cmr_q_dbg_attrib "unit" 0.0;
  ok "attrib: logging helper callable without changing state"
    (!cmr_q_attr_branch_contexts = 0 && !cmr_q_attr_endpoint_queries = 0);;

Printf.printf "T11_149_2_GOAL_KERNEL checks=%d failures=%d\n%!"
  !checks !failures;;
