(* Driver for tests/t11_143_1_redundant_solve_selftest.sh (T11.143.1).
 *
 * The shell script prepends tests/bridge_cmul_cert_shim.ml,
 * tests/t11_143_1_redundant_solve_shim.ml and the three production blocks
 * CMR_CERT_STANDALONE (tools/bridge_cmul.ml), FWD_CERT_STANDALONE
 * (tools/bridge_fwd_mont.ml) and BRIDGE_LC_STANDALONE (tools/bridge.ml)
 * verbatim, then runs this driver in the real HOL Light kernel.
 *
 * It checks, for all three bridges:
 *   - identical verdict and kernel-checked certificate for feasible,
 *     equality/degenerate, and Chvatal-Gomory integer-cut systems;
 *   - an infeasible system that generates no cuts is refused with the exact
 *     bridge NOMATCH failure after exactly ONE LP solve (the redundant second
 *     solve is absent);
 *   - a system that generates cuts still reaches the SECOND LP solve and
 *     returns the same valid certificate;
 *   - unsuccessful/exception-raising LP calls contribute CPU time to the
 *     gated timing counter.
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

let var name = mk_var(name, `:int`);;
let lit k = bridge_int_lit k;;
let le a b = BRIDGE_INT_LE a b;;
let i = Num.num_of_int;;

let starts_with p s =
  let n = String.length p in
  String.length s >= n && String.sub s 0 n = p;;

let expect_nomatch name prefix f =
  let msg = ref "" in
  (try ignore (f ())
   with Failure s -> msg := s
      | _ -> ());
  let ok = starts_with prefix !msg in
  check name ok;
  if not ok then Printf.printf "  message: %s\n%!" !msg;
  ok;;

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

(* --- shared system shapes ------------------------------------------- *)

let mk_feasible () =
  let x = var "rx" and y = var "ry" and z = var "rz" in
  ([ASSUME (le x y); ASSUME (le y z)], le x z);;

let mk_equality () =
  let x = var "ex" and y = var "ey" in
  ([ASSUME (le x y); ASSUME (le y x)], mk_eq(x,y));;

let mk_cuts () =
  let x = var "kx" and y = var "ky" in
  let two_x = mk_binop bridge_int_mul_tm (lit (i 2)) x in
  ([ASSUME (le two_x (lit (i 1))); ASSUME (le (lit (i 1)) two_x)],
   le x y);;

let mk_no_cuts_refusal () =
  let x = var "nx" in
  ([ASSUME (le x (lit (i 0)))], le (lit (i 1)) x);;

(* --- CMR certificate bridge ----------------------------------------- *)

let () =
  cmr_stat_enabled := true;
  cmr_stat_reset ();
  let (ths, goal) = mk_feasible () in
  let th = cmr_linear_cert_prove ths goal in
  check_cert "cmr feasible" ths goal th;
  check "cmr feasible: one LP call" (!cmr_stat_lp_calls = 1);

  cmr_stat_reset ();
  let (ths, goal) = mk_equality () in
  let th = cmr_linear_cert_prove ths goal in
  check_cert "cmr equality" ths goal th;
  check "cmr equality: two LP calls" (!cmr_stat_lp_calls = 2);

  cmr_stat_reset ();
  let (ths, goal) = mk_cuts () in
  let th = cmr_linear_cert_prove ths goal in
  check_cert "cmr integer cuts" ths goal th;
  Printf.printf "  cmr cuts lp_calls=%d\n%!" !cmr_stat_lp_calls;
  check "cmr integer cuts: second LP solve reached" (!cmr_stat_lp_calls = 2);

  cmr_stat_reset ();
  let (ths, goal) = mk_no_cuts_refusal () in
  ignore (expect_nomatch "cmr no-cuts refusal" "CMR_CERT_NOMATCH"
    (fun () -> cmr_linear_cert_prove ths goal));
  check "cmr no-cuts: exactly one LP call" (!cmr_stat_lp_calls = 1)
;;

let () =
  cmr_stat_enabled := true;
  cmr_stat_reset ();
  let (ths, goal) = mk_no_cuts_refusal () in
  for _ = 1 to 2000 do
    (try ignore (cmr_linear_cert_prove ths goal) with Failure _ -> ())
  done;
  check "cmr failed LP calls counted" (!cmr_stat_lp_calls = 2000);
  check "cmr failed LP CPU time accumulated" (!cmr_stat_lp_seconds > 0.0);
  Printf.printf "  cmr failed_lp_seconds=%.6f\n%!" !cmr_stat_lp_seconds
;;

(* --- FWD certificate bridge ----------------------------------------- *)

let fwd_reset () = Hashtbl.clear fwd_stat_table;;
let fwd_count name =
  let (c, _, _) = fwd_stat_entry name in !c;;
let fwd_time name =
  let (_, _, t) = fwd_stat_entry name in !t;;

let () =
  check "fwd stats enabled by test environment" fwd_stat_enabled;
  fwd_reset ();
  let (ths, goal) = mk_feasible () in
  let th = fwd_linear_cert_prove ths goal in
  check_cert "fwd feasible" ths goal th;
  check "fwd feasible: one LP call" (fwd_count "lp_calls" = 1);
  check "fwd feasible: one OK LP" (fwd_count "cert_lp_ok" = 1);

  fwd_reset ();
  let (ths, goal) = mk_equality () in
  let th = fwd_linear_cert_prove ths goal in
  check_cert "fwd equality" ths goal th;
  check "fwd equality: two LP calls" (fwd_count "lp_calls" = 2);
  check "fwd equality: two OK LPs" (fwd_count "cert_lp_ok" = 2);

  fwd_reset ();
  let (ths, goal) = mk_cuts () in
  let th = fwd_linear_cert_prove ths goal in
  check_cert "fwd integer cuts" ths goal th;
  Printf.printf "  fwd cuts lp_calls=%d ok=%d fail=%d\n%!"
    (fwd_count "lp_calls") (fwd_count "cert_lp_ok")
    (fwd_count "cert_lp_fail");
  check "fwd integer cuts: two LP calls" (fwd_count "lp_calls" = 2);
  check "fwd integer cuts: first failed, second succeeded"
    (fwd_count "cert_lp_fail" = 1 && fwd_count "cert_lp_ok" = 1);

  fwd_reset ();
  let (ths, goal) = mk_no_cuts_refusal () in
  ignore (expect_nomatch "fwd no-cuts refusal" "FWD_CERT_NOMATCH"
    (fun () -> fwd_linear_cert_prove ths goal));
  check "fwd no-cuts: exactly one LP call" (fwd_count "lp_calls" = 1);
  check "fwd no-cuts: exactly one failed LP" (fwd_count "cert_lp_fail" = 1)
;;

let () =
  fwd_reset ();
  let (ths, goal) = mk_no_cuts_refusal () in
  for _ = 1 to 2000 do
    (try ignore (fwd_linear_cert_prove ths goal) with Failure _ -> ())
  done;
  check "fwd failed LP calls counted" (fwd_count "cert_lp_fail" = 2000);
  check "fwd failed LP CPU time accumulated" (fwd_time "cert_lp_fail" > 0.0);
  Printf.printf "  fwd failed_lp_seconds=%.6f\n%!" (fwd_time "cert_lp_fail")
;;

(* --- BLC certificate bridge (tools/bridge.ml) ----------------------- *)

let () =
  blc_stat_enabled := true;
  blc_stat_reset ();
  let (ths, goal) = mk_feasible () in
  let th = blc_linear_cert_prove ths goal in
  check_cert "blc feasible" ths goal th;
  check "blc feasible: one LP call"
    (!blc_stat_lp_calls = 1 && !blc_stat_lp_ok = 1);

  blc_stat_reset ();
  let (ths, goal) = mk_equality () in
  let th = blc_linear_cert_prove ths goal in
  check_cert "blc equality" ths goal th;
  check "blc equality: two LP calls"
    (!blc_stat_lp_calls = 2 && !blc_stat_lp_ok = 2);

  blc_stat_reset ();
  let (ths, goal) = mk_cuts () in
  let th = blc_linear_cert_prove ths goal in
  check_cert "blc integer cuts" ths goal th;
  Printf.printf "  blc cuts calls=%d ok=%d fail=%d\n%!"
    !blc_stat_lp_calls !blc_stat_lp_ok !blc_stat_lp_fail;
  check "blc integer cuts: two LP calls, first failed, second succeeded"
    (!blc_stat_lp_calls = 2 && !blc_stat_lp_fail = 1 &&
     !blc_stat_lp_ok = 1);

  blc_stat_reset ();
  let (ths, goal) = mk_no_cuts_refusal () in
  ignore (expect_nomatch "blc no-cuts refusal" "BLC_CERT_NOMATCH"
    (fun () -> blc_linear_cert_prove ths goal));
  check "blc no-cuts: exactly one LP call"
    (!blc_stat_lp_calls = 1 && !blc_stat_lp_fail = 1)
;;

let () =
  blc_stat_enabled := true;
  blc_stat_reset ();
  let (ths, goal) = mk_no_cuts_refusal () in
  for _ = 1 to 2000 do
    (try ignore (blc_linear_cert_prove ths goal) with Failure _ -> ())
  done;
  check "blc failed LP calls counted"
    (!blc_stat_lp_calls = 2000 && !blc_stat_lp_fail = 2000);
  check "blc failed LP CPU time accumulated" (!blc_stat_lp_seconds > 0.0);
  Printf.printf "  blc failed_lp_seconds=%.6f\n%!" !blc_stat_lp_seconds
;;

Printf.printf "#   T11_143_1_REDUNDANT_SOLVE_OK checks=%d failures=%d\n%!"
  !checks !failures;;
if !failures <> 0 then exit 1;;
