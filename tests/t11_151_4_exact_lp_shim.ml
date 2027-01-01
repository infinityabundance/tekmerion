(* Minimal pure-OCaml shim for tests/t11_151_4_exact_lp_selftest.sh.
 *
 * The shell script prepends this shim, the exact block between
 * BEGIN/END FWD_LP_STANDALONE extracted verbatim from
 * tools/bridge_fwd_mont.ml, and tests/t11_151_4_exact_lp_driver.ml, then
 * runs the result in the pinned HOL Light OCaml toplevel together with
 * HOL's own Zarith-backed `Bignum' module (the same exact rational
 * arithmetic the production bridge uses).
 *
 * `open Bignum' brings `Num', `Big_int', `numdom' and `gcd_num' into
 * scope exactly as HOL Light's hol_lib.ml does for the production bridge
 * (`include Bignum').  The stats hooks below are populated (the production
 * hooks are gated on TEKMERION_FWD_STATS) so the driver can assert that
 * the deterministic fallback path is exercised and that integer inputs
 * are solved without fallback.
 *
 * The functions under test are the extracted block itself, not copies.
 *)

open Bignum;;

module Num = Bignum.Num;;
module Big_int = Bignum.Big_int;;

let fwd_zero = Num.num_of_int 0;;
let fwd_one = Num.num_of_int 1;;

let fwd_stat_enabled = true;;

let fwd_stat_table : (string, int ref * int ref * float ref) Hashtbl.t =
  Hashtbl.create 64;;

let fwd_stat_entry name =
  match Hashtbl.find_opt fwd_stat_table name with
  | Some e -> e
  | None ->
      let e = (ref 0, ref 0, ref 0.0) in
      Hashtbl.add fwd_stat_table name e;
      e;;

let fwd_stat_call name dt derived =
  if fwd_stat_enabled then begin
    let (c, d, t) = fwd_stat_entry name in
    incr c;
    d := !d + derived;
    t := !t +. dt
  end;;

let fwd_stat_add name n =
  if fwd_stat_enabled then begin
    let (c, _, _) = fwd_stat_entry name in
    c := !c + n
  end;;

let fwd_stat_count name =
  match Hashtbl.find_opt fwd_stat_table name with
  | Some (c, _, _) -> !c
  | None -> 0;;
