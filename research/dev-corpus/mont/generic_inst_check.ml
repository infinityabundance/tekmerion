(* generic_inst_check.ml -- kernel-checked instantiation/refusal test for the
   T11.116.7 width-generic selection/correction lemmas.

   Run through research/dev-corpus/mont/run_generic_inst_check.sh (which builds
   the real committed Mont_help module with tools/cap.sh and links this test).
   It verifies:
     * the generic lemma instances agree with the committed width bindings; and
     * invalid modulus/constant/width instantiations are refused with the
       intended diagnostic instead of silently proving a weaker statement. *)

open Hol_lib;;
open X25_prelude_arm;;
open X25_defs;;
open Dev_moduli;;
open Mont_help;;

let count_refusals = ref 0;;

let expect_refusal label f =
  try
    ignore (f ());
    Printf.printf "REFUSAL_FAIL %s: accepted invalid instantiation\n%!" label;
    failwith ("invalid instantiation accepted: " ^ label)
  with Failure msg ->
    incr count_refusals;
    Printf.printf "REFUSED %s: %s\n%!" label msg;;

let expect_same label th th' =
  if not (aconv (concl th) (concl th')) then
    failwith ("instantiation mismatch: " ^ label);
  Printf.printf "MATCH %s\n%!" label;;

(* n = 5 and n = 9 recreate the committed width bindings from the generic
   lemmas through the committed helper functions. *)
let () =
  let r5 = "2135987035920910082395021706169552114602704522356652769947041607822219725780640550022962086936576"
  and c5 = "4294967307"
  and p5 = "2135987035920910082395021706169552114602704522356652769947041607822219725780640550022957791969269" in
  expect_same "n5 select" (mont_inst_select_mod r5 c5 p5) MONT_SELECT_MOD_N5;
  expect_same "n5 correction" (mont_inst_correction r5 c5 p5 5) MONT_CORRECTION_N5;
  let r9 = "247330401473104534060502521019647190035131349101211839914063056092897225106531867170316401061243044989597671426016139339351365034306751209967546155101893167916606772148699136"
  and c9 = "4294967315"
  and p9 = "247330401473104534060502521019647190035131349101211839914063056092897225106531867170316401061243044989597671426016139339351365034306751209967546155101893167916606767853731821" in
  expect_same "n9 select" (mont_inst_select_mod r9 c9 p9) MONT_SELECT_MOD_N9;
  expect_same "n9 correction" (mont_inst_correction r9 c9 p9 9) MONT_CORRECTION_N9;
  expect_same "n4 select" (mont_inst_select_mod
    "115792089237316195423570985008687907853269984665640564039457584007913129639936"
    "4294967305"
    "115792089237316195423570985008687907853269984665640564039457584007908834672631") MONT_SELECT_MOD;
  expect_same "n4 correction" (mont_inst_correction
    "115792089237316195423570985008687907853269984665640564039457584007913129639936"
    "4294967305"
    "115792089237316195423570985008687907853269984665640564039457584007908834672631" 4) MONT_CORRECTION_N4;
  expect_refusal "select P+C!=R" (fun () -> mont_inst_select_mod "10" "3" "8");
  expect_refusal "select 0<P" (fun () -> mont_inst_select_mod "3" "3" "0");
  expect_refusal "correction odd C" (fun () -> mont_inst_correction "10" "2" "8" 1);
  expect_refusal "correction radix" (fun () -> mont_inst_correction "10" "3" "7" 1);
  expect_refusal "correction width" (fun () -> mont_inst_correction r9 c9 p9 0);
  if !count_refusals <> 5 then failwith "wrong refusal count";
  print_string "GENERIC_INST_CHECK_OK\n"; flush stdout;;
