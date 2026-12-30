(* Extra minimal HOL Light shim for tests/t11_143_1_redundant_solve_selftest.sh.
 *
 * tests/bridge_cmul_cert_shim.ml supplies cmr_zero/cmr_one and the shared
 * bridge.ml linear-form/helper layer.  This file adds only the small aliases
 * the extracted FWD_CERT_STANDALONE and BRIDGE_LC_STANDALONE blocks expect:
 *   - fwd_zero/fwd_one and the fwd helper aliases from bridge_fwd_mont.ml;
 *   - bridge_lf_atoms from tools/bridge.ml.
 * The functions under test remain the extracted production blocks verbatim.
 *)

let fwd_zero = Num.num_of_int 0;;
let fwd_one = Num.num_of_int 1;;
let fwd_two = Num.num_of_int 2;;
let fwd_pow2 k = Num.power_num fwd_two (Num.num_of_int k);;
let fwd_collect_atoms rows =
  setify (List.concat (List.map (fun (_,(xs,_)) -> List.map fst xs) rows));;

let bridge_lf_atoms form = List.map fst (fst form);;
