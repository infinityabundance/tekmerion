(* Driver for tests/bridge_cache_retention_selftest.sh (T11.126.14).
 *
 * The shell script prepends a minimal prelude and the prefix of tools/bridge.ml
 * through `BRIDGE_FINISH_KEEP_ALG_TAC` (before the bignum-only sentence-9
 * tactics), so the assertions below run the shipped cache policy, bounded
 * insertion, aggregate builder and carrier-kit builder in the real HOL Light
 * kernel.  The only shim is `BIGNUM_OF_WORDLIST_EQ_0 = TRUTH` for a lemma
 * referenced in an unused conversion branch; it is not on any exercised path.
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

let bvar name = mk_var(name, `:bool`);;
let ivar name = mk_var(name, `:int`);;
let lit k = bridge_int_lit (Num.num_of_int k);;
let badd a b = mk_binop bridge_int_add_tm a b;;
let bmul a b = mk_binop bridge_int_mul_tm a b;;
let beq a b = mk_eq(a,b);;

let bitval_atom name =
  mk_comb(bridge_int_of_num_tm,
          mk_comb(`bitval:bool->num`, bvar name));;

let chain i =
  let x0 = ivar (Printf.sprintf "sc_x0_%d" i) in
  let x1 = ivar (Printf.sprintf "sc_x1_%d" i) in
  let c0 = bitval_atom (Printf.sprintf "sc_b0_%d" i) in
  let c1 = bitval_atom (Printf.sprintf "sc_b1_%d" i) in
  let c2 = bitval_atom (Printf.sprintf "sc_b2_%d" i) in
  let th0 = ASSUME (beq (badd x0 c1) (bmul (lit 2) c0)) in
  let th1 = ASSUME (beq (badd x1 c2) (bmul (lit 2) c1)) in
  let row th =
    match bridge_lf_row_of_thm th with
    | Some f -> f
    | None -> failwith "selftest: limb is not linear" in
  ([(th0, row th0); (th1, row th1)], [th0; th1]);;

let context_of ths =
  List.concat (List.map (fun th -> concl th :: hyp th) ths);;

let agg_len () = List.length !bridge_aggregate_cache;;
let ctx_len () = List.length !bridge_aggregate_context;;
let carrier_len () = List.length !bridge_cert_carrier_cache;;

let carrier i =
  let v = ivar (Printf.sprintf "sc_v_%d" i) in
  let th0 = ASSUME (beq (bmul (lit 2) v) (lit (i + 3))) in
  (th0, v);;

(* 1. The bounded-cons helper itself trims to the declared limit. *)
let () =
  let limit = bridge_cache_limit in
  let xs = List.init (limit + 25) (fun i -> i) in
  let out = List.fold_left (fun acc i -> bridge_cache_bounded_cons i acc)
      [] xs in
  check "bound: cache limit positive" (limit > 0 && limit <= 1024);
  check "bound: bounded_cons caps at limit"
    (List.length out = limit);
  check "bound: bounded_cons keeps newest"
    (match out with h :: _ -> h = limit + 24 | [] -> false);;

(* 2. Repeated distinct aggregate/carrier constructions stay bounded, and the
   context list is cleared immediately on read. *)
let () =
  let n = bridge_cache_limit + 16 in
  let built = ref 0 in
  for i = 1 to n do
    let (eqs, ths) = chain i in
    bridge_aggregate_context := context_of ths;
    let aggs = bridge_aggregates eqs in
    if List.length aggs = 1 then incr built;
    if ctx_len () <> 0 then incr failures
  done;
  check "agg: every distinct chain builds one aggregate"
    (!built = n);
  check "agg: cache entries capped at limit"
    (agg_len () = bridge_cache_limit);
  check "agg: context cleared on every call"
    (ctx_len () = 0);
  let ok = ref 0 in
  for i = 1 to n do
    let (th0, v) = carrier i in
    match bridge_cert_carrier_kit th0 v (Num.num_of_int 2) with
    | Some _ -> incr ok
    | None -> ()
  done;
  check "carrier: every distinct kit builds"
    (!ok = n);
  check "carrier: cache entries capped at limit"
    (carrier_len () = bridge_cache_limit);;

(* 3. Normal attempt exit: reuse inside the attempt, clear on exit. *)
let () =
  let inside = ref (0, 0, 0, 0, 0, 0) in
  let t = bridge_attempt_tac (fun g ->
      let (eqs, ths) = chain 9001 in
      bridge_aggregate_context := context_of ths;
      let a1 = bridge_aggregates eqs in
      let l1 = agg_len () in
      bridge_aggregate_context := context_of ths;
      let a2 = bridge_aggregates eqs in
      let l2 = agg_len () in
      let (cth, cv) = carrier 9001 in
      let k1 = bridge_cert_carrier_kit cth cv (Num.num_of_int 2) in
      let cl1 = carrier_len () in
      let k2 = bridge_cert_carrier_kit cth cv (Num.num_of_int 2) in
      let cl2 = carrier_len () in
      inside :=
        ((if List.length a1 = 1 then 1 else 0),
         (if List.length a2 = 1 then 1 else 0), l1, l2,
         (if k1 <> None && k2 <> None then 1 else 0),
         (if cl1 = 1 && cl2 = 1 then 1 else 0));
      ALL_TAC g) in
  ignore (t ([], `T`));
  let (a1, a2, l1, l2, kk, cl) = !inside in
  check "attempt: aggregate builds and reuses inside attempt"
    (a1 = 1 && a2 = 1 && l1 = 1 && l2 = 1);
  check "attempt: carrier kit builds and reuses inside attempt"
    (kk = 1 && cl = 1);
  check "attempt: normal exit clears all caches"
    (agg_len () = 0 && ctx_len () = 0 && carrier_len () = 0);
  check "attempt: depth returns to zero" (!bridge_attempt_depth = 0);;

(* 4. Abandoned attempt: exception exit clears all caches. *)
let () =
  let caught = ref false in
  (try
     let t = bridge_attempt_tac (fun g ->
         let (eqs, ths) = chain 9002 in
         bridge_aggregate_context := context_of ths;
         ignore (bridge_aggregates eqs);
         let (cth, cv) = carrier 9002 in
         ignore (bridge_cert_carrier_kit cth cv (Num.num_of_int 2));
         failwith "abandoned-attempt") in
     ignore (t ([], `T`))
   with Failure _ -> caught := true);
  check "attempt: exception propagated" !caught;
  check "attempt: exception exit clears all caches"
    (agg_len () = 0 && ctx_len () = 0 && carrier_len () = 0);
  check "attempt: depth returns to zero after exception"
    (!bridge_attempt_depth = 0);;

(* 5. Nested attempt (entry around shared close): inner exit must not clear
   early; outer exit clears. *)
let () =
  let inner_kept = ref false in
  let t = bridge_attempt_tac (fun g ->
      let (eqs, ths) = chain 9003 in
      bridge_aggregate_context := context_of ths;
      ignore (bridge_aggregates eqs);
      let inner = bridge_attempt_tac (fun g2 ->
          let (cth, cv) = carrier 9003 in
          ignore (bridge_cert_carrier_kit cth cv (Num.num_of_int 2));
          ALL_TAC g2) in
      ignore (inner g);
      inner_kept := (agg_len () = 1 && carrier_len () = 1
                     && !bridge_attempt_depth = 1);
      ALL_TAC g) in
  ignore (t ([], `T`));
  check "attempt: nested inner exit preserves cache"
    !inner_kept;
  check "attempt: outer exit clears nested cache"
    (agg_len () = 0 && ctx_len () = 0 && carrier_len () = 0);
  check "attempt: depth returns to zero after nesting"
    (!bridge_attempt_depth = 0);;

(* 6. Direct clearing hook. *)
let () =
  let (eqs, ths) = chain 9004 in
  bridge_aggregate_context := context_of ths;
  ignore (bridge_aggregates eqs);
  let (cth, cv) = carrier 9004 in
  ignore (bridge_cert_carrier_kit cth cv (Num.num_of_int 2));
  bridge_clear_attempt_caches ();
  check "hook: direct clear empties all caches"
    (agg_len () = 0 && ctx_len () = 0 && carrier_len () = 0);;

Printf.printf "BRIDGE_CACHE_RETENTION_OK checks=%d failures=%d\n%!"
  !checks !failures;;
if !failures > 0 then exit 1;;
