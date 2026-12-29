(* Minimal pure-OCaml shim for tests/simplex_zero_skip_selftest.sh.
 *
 * The shell script prepends this shim, the exact `*_cert_lp_feasible'
 * functions extracted verbatim from tools/bridge_cmul.ml,
 * tools/bridge_fwd_mont.ml and tools/bridge.ml, and
 * tests/simplex_zero_skip_selftest_driver.ml, then runs the result in the
 * pinned HOL Light OCaml toplevel together with HOL's own Zarith-backed
 * `Bignum.Num' rational module (the same exact rational arithmetic the
 * production bridge uses).
 *
 * The shim only supplies the definitions the standalone functions reference
 * from their surrounding modules:
 *   - cmr_zero/cmr_one from tools/bridge_cmul.ml;
 *   - fwd_zero/fwd_one and the fwd_stat_call no-op (the driver does not set
 *     TEKMERION_FWD_STATS) from tools/bridge_fwd_mont.ml;
 *   - num_0/num_1 from HOL Light's lib.ml, used by tools/bridge.ml.
 *
 * The functions under test are the extracted block itself, not copies.
 *)

module Num = Bignum.Num;;

let cmr_zero = Num.num_of_int 0;;
let cmr_one = Num.num_of_int 1;;
let fwd_zero = Num.num_of_int 0;;
let fwd_one = Num.num_of_int 1;;
let num_0 = Num.num_of_int 0;;
let num_1 = Num.num_of_int 1;;

let fwd_stat_call _name _dt _derived = ();;
