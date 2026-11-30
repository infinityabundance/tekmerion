(* P2 driver: exercise tools/step_controller.ml in a real HOL Light session.

   The provider is deliberately simple and structural: strip a universal
   quantifier, split a conjunction, discharge an implication, otherwise close
   with ARITH_TAC.  It is the "creative part" the controller leaves to a
   caller; the controller owns the stack and the per-step channel.

   Success prints one STEP_JSON line per step, then STEP_CONTROLLER_OK.
*)

let step_controller_driver_provider (gs : goal list) : string * tactic =
  let tm = snd (List.hd gs) in
  if is_forall tm then ("GEN_TAC", GEN_TAC)
  else if is_conj tm then ("CONJ_TAC", CONJ_TAC)
  else if is_imp tm then ("DISCH_TAC", DISCH_TAC)
  else ("ARITH_TAC", ARITH_TAC);;

let step_controller_driver_log (s : string) : unit =
  print_endline ("STEP_JSON " ^ s);;

let () =
  let goal1 = `!x y. x + y = y + x` in
  let th1 =
    step_controller ~log:step_controller_driver_log
      step_controller_driver_provider goal1
  in
  if not (aconv (concl th1) goal1) then begin
    print_endline "STEP_CONTROLLER_FAIL concl mismatch on goal1";
    exit 1
  end;
  let goal2 = `(1 + 1 = 2) /\ (2 + 2 = 4)` in
  let th2 =
    step_controller ~log:step_controller_driver_log
      step_controller_driver_provider goal2
  in
  if not (aconv (concl th2) goal2) then begin
    print_endline "STEP_CONTROLLER_FAIL concl mismatch on goal2";
    exit 1
  end;
  print_endline "STEP_CONTROLLER_OK";;
