(* ========================================================================= *)
(* x25_bridge_arm_probe.ml -- run the shared bridge on an ARM corpus capture.*)
(*                                                                           *)
(* XCII.602.  Given an AArch64 corpus object and its HOL query, this driver  *)
(* reproduces the emitted simulation prefix up to the accumulator, applies   *)
(* `ACCUMULATOR_ASSUM_LIST` + `DESUM_RULE`, and audits the resulting real     *)
(* equations with `X25_bridge.dev_transfer_audit`.  It prints the typed       *)
(* marker line and the audit counts; it does not close the goal.             *)
(*                                                                           *)
(* Configuration is by environment so the same binary serves every family:   *)
(*   X25_OBJECT   absolute path to the .o                                  *)
(*   X25_QUERY    absolute path to the statement file (`...` term)          *)
(*   X25_MC       machine-code constant name (e.g. bignum_demont_dev_n4_mc) *)
(*   X25_STEPS    number of executed instructions (e.g. 25)                 *)
(*   X25_LIMBS    limb count for the digitize pass (e.g. 4)                 *)
(*   X25_DIGITIZE comma-separated argument names to digitize (e.g. x or x,y)*)
(*   X25_TAG      marker tag (e.g. MONT_DEMONT_N4)                          *)
(*                                                                           *)
(* Run under `tools/cap.sh --timeout 900 3G`; exits non-zero on a tactic     *)
(* exception.                                                                *)
(* ========================================================================= *)

open Hol_lib;;
open X25_prelude_arm;;
open X25_defs;;
open X25_bridge;;

let getenv name =
  try Sys.getenv name
  with Not_found -> failwith ("x25_bridge_arm_probe: missing " ^ name);;

let split_on_char c s =
  let out = ref [] and buf = Buffer.create 16 in
  String.iter
    (fun ch ->
      if ch = c then (out := Buffer.contents buf :: !out; Buffer.clear buf)
      else Buffer.add_char buf ch)
    s;
  out := Buffer.contents buf :: !out;
  List.rev !out;;

let read_all path =
  let ic = open_in_bin path in
  let n = in_channel_length ic in
  let s = really_input_string ic n in
  close_in ic; s;;

(* The statement file is a term enclosed in backticks. *)
let parse_statement path =
  let s = String.trim (read_all path) in
  let n = String.length s in
  if n < 2 || s.[0] <> '`' || s.[n-1] <> '`'
  then failwith "x25_bridge_arm_probe: statement is not a backtick term";
  parse_term (String.sub s 1 (n - 2));;

let object_path = getenv "X25_OBJECT";;
let query_path = getenv "X25_QUERY";;
let mc_name = getenv "X25_MC";;
let steps = int_of_string (getenv "X25_STEPS");;
let limbs = int_of_string (getenv "X25_LIMBS");;
let digitize = split_on_char ',' (getenv "X25_DIGITIZE");;
let tag = getenv "X25_TAG";;

let mc = define_from_elf mc_name object_path;;
let exec_name = mc_name ^ "_EXEC";;
let exec_rule = ARM_MK_EXEC_RULE mc;;

let capture_goal = parse_statement query_path;;

let range = (1--steps);;

let digitize_tac =
  EVERY (List.map
    (fun v ->
       BIGNUM_DIGITIZE_TAC (v ^ "_")
         (parse_term (Printf.sprintf "bignum_from_memory (%s,%d) s0" v limbs)))
    digitize);;

let prefix =
  REPEAT GEN_TAC THEN
  REWRITE_TAC[C_ARGUMENTS; C_RETURN; SOME_FLAGS; NONOVERLAPPING_CLAUSES] THEN
  DISCH_THEN (REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
  ENSURES_INIT_TAC "s0" THEN
  digitize_tac THEN
  ARM_ACCSTEPS_TAC exec_rule range range THEN
  ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN
  ACCUMULATOR_ASSUM_LIST
    (fun ths ->
       let des = DESUM_RULE ths in
       let audit = dev_transfer_audit des in
       dev_print_audit audit;
       Printf.printf "%s_ACCUMULATOR desummed=%d transferred=%d failed=%d\n%!"
         tag (List.length des) audit.dev_count
         (List.length audit.dev_failures);
       ALL_TAC);;

g capture_goal;;

(try
   e prefix;
   Printf.printf "%s_PROBE_OK\n%!" tag
 with exn ->
   Printf.printf "%s_PROBE_EXCEPTION %s\n%!" tag (Printexc.to_string exn);
   exit 2);;

let (_, gl, _) = hd (p());;
Printf.printf "%s_RESIDUAL_GOALS=%d\n%!" tag (List.length gl);;
Printf.printf "%s_PROBE_END\n%!" tag;;
