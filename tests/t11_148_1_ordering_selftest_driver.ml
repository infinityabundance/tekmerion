(* Driver for tests/t11_148_1_ordering_selftest.sh.
 *
 * The shell script prepends tests/bridge_cmul_cert_shim.ml and the block
 * between BEGIN/END CMR_QUOT_STANDALONE in tools/bridge_cmul.ml, so every
 * assertion runs inside the real HOL Light kernel.  All terms are abstract
 * variables, generic widths and small constants; no task, register, modulus
 * or atom name appears.  Checks:
 *   - the envelope strategy rank and deterministic envelope/legacy plans;
 *   - the default-new-order env toggle and the legacy env override;
 *   - hoisted per-candidate bound caches persist across envelope passes and
 *     remain separate per candidate;
 *   - the exact legacy strategy sequence remains add -> none -> sub -> either.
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

let env_is name =
  try Sys.getenv name = "1" with Not_found -> false;;
let expect_legacy = env_is "T11_148_EXPECT_LEGACY";;

let lit = bridge_int_lit;;
let le a b = BRIDGE_INT_LE a b;;

(* --- 1. Scheduling order ------------------------------------------- *)

let () =
  ok "rank: none < add=sub < either"
    (cmr_q_strategy_envelope_rank "none" = 0 &&
     cmr_q_strategy_envelope_rank "add" = 1 &&
     cmr_q_strategy_envelope_rank "sub" = 1 &&
     cmr_q_strategy_envelope_rank "either" = 2 &&
     List.for_all (fun s ->
         cmr_q_strategy_envelope_rank "none" <= cmr_q_strategy_envelope_rank s)
       cmr_q_strategy_names);
  ok "envelope_pass_order is none,add,sub,either"
    (cmr_q_envelope_pass_order = ["none"; "add"; "sub"; "either"]);
  ok "legacy_strategy_order is add,none,sub,either"
    (cmr_q_legacy_strategy_order = ["add"; "none"; "sub"; "either"]);
  ok "envelope plan: all none passes precede add/sub/either"
    (cmr_q_envelope_plan 3 =
       [(0,"none"); (1,"none"); (2,"none");
        (0,"add"); (1,"add"); (2,"add");
        (0,"sub"); (1,"sub"); (2,"sub");
        (0,"either"); (1,"either"); (2,"either")]);
  ok "legacy plan: per-candidate add,none,sub,either"
    (cmr_q_legacy_plan 2 =
       [(0,"add"); (0,"none"); (0,"sub"); (0,"either");
        (1,"add"); (1,"none"); (1,"sub"); (1,"either")]);
  ok "default order is envelope (env toggle off)"
    (if expect_legacy then !cmr_q_order_legacy && cmr_q_order_name () = "legacy"
     else not !cmr_q_order_legacy && cmr_q_order_name () = "envelope");;

(* --- 2. Bound caches persist across envelope passes ---------------- *)

let () =
  let r = mk_var("r", `:int`) in
  let goal0 = le (lit (Num.num_of_int 0)) r in
  let goal1 = le (lit (Num.num_of_int 1)) r in
  let caches = cmr_q_make_cand_caches 2 in
  ok "caches: two distinct per-candidate refs"
    (cmr_q_cand_cache caches 0 != cmr_q_cand_cache caches 1);
  let calls0 = ref 0 and calls1 = ref 0 in
  let prove0 () = incr calls0; ASSUME goal0 in
  let prove1 () = incr calls1; ASSUME goal1 in
  let plan = cmr_q_envelope_plan 2 in
  let reused0 = ref false and reused1 = ref false in
  List.iter (fun (idx, strat) ->
      ignore strat;
      let g = if idx = 0 then goal0 else goal1 in
      let p = if idx = 0 then prove0 else prove1 in
      let cache = cmr_q_cand_cache caches idx in
      let (_, reused) = cmr_q_bound_memo_prove cache g p in
      if reused && idx = 0 then reused0 := true;
      if reused && idx = 1 then reused1 := true) plan;
  ok "cache: candidate 0 bound solved once across all four passes"
    (!calls0 = 1 && !reused0);
  ok "cache: candidate 1 bound solved once across all four passes"
    (!calls1 = 1 && !reused1);
  (* fresh cache still re-solves: no accidental sharing *)
  let fresh = ref [] in
  let calls_fresh = ref 0 in
  let (_, reused_fresh) =
    cmr_q_bound_memo_prove fresh goal0 (fun () ->
        incr calls_fresh; ASSUME goal0) in
  ok "cache: fresh cache does not reuse candidate cache"
    (!calls_fresh = 1 && not reused_fresh);;

(* --- 3. Logging helper still callable ------------------------------- *)

let () =
  cmr_q_dbg_quot_success 1 "atom_z" "none" "none" "none" "FINISH_BRANCH" 0.25;
  ok "logging helper callable" true;;

Printf.printf "T11_148_1_ORDER_KERNEL checks=%d failures=%d\n%!"
  !checks !failures;;
