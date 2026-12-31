(* Driver for tests/t11_147_1_quotient_instrumentation_selftest.sh.
 *
 * The shell script prepends tests/bridge_cmul_cert_shim.ml and the block
 * between BEGIN/END CMR_QUOT_STANDALONE in tools/bridge_cmul.ml, so every
 * assertion runs inside the real HOL Light kernel.  All terms are abstract
 * variables, generic widths and small constants; no task, register, modulus
 * or atom name appears.  Checks:
 *   - the documented quotient-strategy range envelopes;
 *   - bound-obligation memoisation: identical goals reuse proved theorems and
 *     cached failures without re-invoking the prover, distinct goals and fresh
 *     caches do not, and cached theorems keep their hypotheses/stamps;
 *   - the explicit success-path logging helpers under TEKMERION_CMR_DEBUG=1.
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
let lit = bridge_int_lit;;
let le a b = BRIDGE_INT_LE a b;;

(* --- 1. Strategy names and certified range envelopes ----------------- *)

let () =
  let p = Num.num_of_int 1000003 in
  let env_ok strat lo hi =
    let (lo', hi') = cmr_q_strategy_envelope p strat in
    Num.eq_num lo lo' && Num.eq_num hi hi' in
  ok "strategy_name: none/add/sub/either"
    (List.map cmr_q_strategy_name cmr_q_strategy_names =
       ["none"; "add"; "sub"; "either"]);
  ok "envelope: none = 0 <= r < p"
    (env_ok "none" cmr_zero p);
  ok "envelope: add = -p <= r < p"
    (env_ok "add" (Num.minus_num p) p);
  ok "envelope: sub = 0 <= r < 2p"
    (env_ok "sub" cmr_zero (Num.mult_num (Num.num_of_int 2) p));
  ok "envelope: either = -p <= r < 2p"
    (env_ok "either" (Num.minus_num p)
       (Num.mult_num (Num.num_of_int 2) p));;

(* --- 2. Bound-obligation memoisation -------------------------------- *)

let () =
  let r = mk_var("r", `:int`) in
  let bound lo =
    le (lit lo) r in
  let g_neg = bound (Num.num_of_int (-7)) in
  let g_neg' = bound (Num.minus_num (Num.num_of_int 7)) in
  let g_zero = bound cmr_zero in
  let g_lt = mk_binop `(<):int->int->bool` r (lit (Num.num_of_int 9)) in

  (* proved bound: first call invokes the prover, identical goal reuses it *)
  let calls = ref 0 in
  let cache = ref [] in
  let prove_neg () =
    incr calls;
    ASSUME g_neg in
  let (res1, reused1) =
    cmr_q_bound_memo_prove cache g_neg prove_neg in
  let (res2, reused2) =
    cmr_q_bound_memo_prove cache g_neg' prove_neg in
  let th_ok = match res1, res2 with
    | (Some th1, _), (Some th2, _) ->
        aconv (concl th1) g_neg && aconv (concl th2) g_neg' &&
        hyp th1 = [g_neg] && hyp th2 = [g_neg] &&
        stamp_ok th1 && stamp_ok th2
    | _ -> false in
  ok "memo: proved bound cached and reused"
    (!calls = 1 && not reused1 && reused2 && th_ok);

  (* distinct goal is not reused *)
  let calls_zero = ref 0 in
  let prove_zero () =
    incr calls_zero;
    ASSUME g_zero in
  let (res3, reused3) =
    cmr_q_bound_memo_prove cache g_zero prove_zero in
  let res3_ok = match res3 with
    | (Some th, _) -> aconv (concl th) g_zero && !calls_zero = 1
    | _ -> false in
  ok "memo: distinct goal invokes prover"
    (not reused3 && res3_ok);

  (* failed obligation is cached, re-raised with the same reason, not re-solved *)
  let calls_fail = ref 0 in
  let prove_fail () =
    incr calls_fail;
    failwith "CMR_Q_TEST_BOUND_NOMATCH" in
  let (res4, reused4) =
    cmr_q_bound_memo_prove cache g_lt prove_fail in
  let (res5, reused5) =
    cmr_q_bound_memo_prove cache g_lt (fun () ->
        incr calls_fail; failwith "SHOULD_NOT_RUN") in
  let fail_ok = match res4, res5 with
    | (None, s1), (None, s2) ->
        s1 = "CMR_Q_TEST_BOUND_NOMATCH" &&
        s2 = "CMR_Q_TEST_BOUND_NOMATCH"
    | _ -> false in
  ok "memo: failed bound cached without re-solving"
    (!calls_fail = 1 && not reused4 && reused5 && fail_ok);

  (* a fresh cache does not reuse an earlier context *)
  let calls_fresh = ref 0 in
  let fresh = ref [] in
  let (res6, reused6) =
    cmr_q_bound_memo_prove fresh g_neg (fun () ->
        incr calls_fresh; ASSUME g_neg) in
  let fresh_ok = match res6 with
    | (Some th, _) -> aconv (concl th) g_neg
    | _ -> false in
  ok "memo: fresh cache re-solves in a new context"
    (!calls_fresh = 1 && not reused6 && fresh_ok);

  (* determinism: replaying the cached queries gives identical results *)
  let (res7, reused7) =
    cmr_q_bound_memo_prove cache g_neg prove_neg in
  let (res8, reused8) =
    cmr_q_bound_memo_prove cache g_lt prove_fail in
  let replay_ok = match res7, res8 with
    | (Some th, _), (None, s) ->
        reused7 && reused8 && aconv (concl th) g_neg &&
        s = "CMR_Q_TEST_BOUND_NOMATCH"
    | _ -> false in
  ok "memo: deterministic replay"
    (replay_ok && !calls = 1 && !calls_fail = 1);;

(* --- 3. Success-path logging helpers (TEKMERION_CMR_DEBUG=1) -------- *)

let () =
  cmr_q_dbg_quot_success 12 "atom_x" "either"
    "either_pos_ge" "either_neg,either_pos_lt,either_pos_ge"
    "FINISH_BRANCH" 0.125;
  cmr_q_dbg_exact_close "p * atom_y";
  ok "logging helpers callable without changing proofs" true;;

Printf.printf "T11_147_1_INSTRUMENT_KERNEL checks=%d failures=%d\n%!"
  !checks !failures;;
