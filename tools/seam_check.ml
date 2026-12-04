(* tools/seam_check.ml — kernel discharge of the checked seam interface (T7.22).
 *
 * `proof_ir::compose_phases` compares, as data, the four facets of a seam
 * between two phase sums: the sign and weight of the surviving boundary term,
 * the range of the shared index, and the semantic identity (carried register).
 * The algebraic cancellation those facets require is *proved* here by the
 * kernel for both conservation signs, rather than accepted from a name match:
 *
 *   addition      outgoing -B^k c_k  against incoming +B^k c_k   (x + --x)
 *   subtraction   outgoing +B^k bo_k against incoming -B^k bo_k  (x + --x)
 *
 * Both theorems have zero hypotheses.  Load and run under `tools/cap.sh`:
 *   H=.bench/hol-light; compile against $H/hol_lib.cmxa as the bridge tools do.
 *)
open Hol_lib;;
open Hol_loader;;

let SEAM_CANCEL_ADD = prove
 (`!k:num c:real. --((&2 pow (64 * k)) * c) + ((&2 pow (64 * k)) * c) = &0`,
  REWRITE_TAC[REAL_ADD_LINV]);;

let SEAM_CANCEL_SUB = prove
 (`!k:num c:real. ((&2 pow (64 * k)) * c) + --((&2 pow (64 * k)) * c) = &0`,
  REWRITE_TAC[REAL_ADD_RINV]);;

Printf.printf "SEAM_CANCEL_ADD hyps=%d\n%!" (List.length (hyp SEAM_CANCEL_ADD));;
Printf.printf "SEAM_CANCEL_SUB hyps=%d\n%!" (List.length (hyp SEAM_CANCEL_SUB));;
Printf.printf "===KERNEL_SEAM_OK===\n%!";;
