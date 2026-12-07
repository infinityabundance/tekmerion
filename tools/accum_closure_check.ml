(* tools/accum_closure_check.ml -- the state-free accumulator identity and the
 * general addition-carry lemma, checked once on the stamped kernel.
 *
 * Both theorems are standalone: this script loads nothing from the project tree
 * (not `tools/bridge.ml`, not `csat_lib.ml`, not the s2n-bignum base).  It is a
 * self-contained copy of the two statements so the kernel check does not depend
 * on how the emitter or bridge happen to be wired:
 *
 *   ADD_CARRY_BITVAL
 *       !B (b:bool) s x y:num.
 *         0 < B /\ s < B /\ B * bitval b + s = x + y
 *         ==> (b <=> B <= x + y)
 *     The addition counterpart of `SUB_FLAG_ARITH` in `tools/bridge.ml`.  It is
 *     general: no 64, no routine name, no field constant.
 *
 *   MADD_ACC_FOLD_STATEFREE
 *       !h0 l0 Z b2 b3 s2 s3:num.
 *         h0 < 2 EXP 64 /\ l0 < 2 EXP 64 /\ Z < 2 EXP 64 /\
 *         b2 = bitval (2 EXP 64 <= l0 + Z) /\
 *         b3 = bitval (2 EXP 64 <= h0 + b2) /\
 *         s2 = (l0 + Z) MOD 2 EXP 64 /\
 *         s3 = (h0 + b2) MOD 2 EXP 64
 *         ==> s2 + 2 EXP 64 * s3 + 2 EXP (2 * 64) * b3 =
 *             2 EXP 64 * h0 + l0 + Z
 *     The two-limb accumulator identity with the carry bits and the truncated
 *     digit sums as named hypotheses (no live state, no memory, no registers).
 *     The proof text is the verified `MADD_ACC_FOLD` proof from
 *     `src/tools/emit.rs` (checked at `.bench/xcii244/probe/fold_only.out`).
 *
 * Run (the existing stamped HOL Light image; no rebuild):
 *
 *   cat tools/accum_closure_check.ml | .bench/hol-light-stamp3/hol.sh
 *
 * `stamp_of : thm -> int list` is the stamped per-theorem axiom mask.  Axiom
 * ids are allocated by `new_axiom`, so the three permitted axioms are
 * 1 = ETA_AX, 2 = SELECT_AX, 3 = INFINITY_AX.
 *)

(* `bitval`/`BITVAL_CLAUSES` are in the standard word library, which the stamped
 * core image does not preload.  Use the canonical definitions, not a local
 * stand-in, so the checked term is the project's `bitval`. *)
needs "Library/words.ml";;

(* ------------------------------------------------------------------------- *)
(* D1: the general addition-carry characterisation.                           *)
(* ------------------------------------------------------------------------- *)

let ADD_CARRY_BITVAL = prove
 (`!B (b:bool) s x y:num.
     0 < B /\ s < B /\ B * bitval b + s = x + y
     ==> (b <=> B <= x + y)`,
  REPEAT GEN_TAC THEN BOOL_CASES_TAC `b:bool` THEN
  REWRITE_TAC[BITVAL_CLAUSES; MULT_CLAUSES; ADD_CLAUSES; EQ_CLAUSES] THEN
  STRIP_TAC THEN ASM_ARITH_TAC);;

(* ------------------------------------------------------------------------- *)
(* D2: the state-free accumulator identity.                                   *)
(*                                                                            *)
(* `MADD_ACC_FOLD_STATEFREE`, proved with the same tactic as the verified      *)
(* `MADD_ACC_FOLD` in the emitted close.  The two digits are split by their    *)
(* carries (`b2`, `b3`), the digit sums are the `MOD 2 EXP 64` of the full     *)
(* sums, and the identity reassembles the two-word value exactly.             *)
(* ------------------------------------------------------------------------- *)

let MADD_ACC_FOLD_STATEFREE = prove
 (`!h0 l0 Z b2 b3 s2 s3:num.
      h0 < 2 EXP 64 /\ l0 < 2 EXP 64 /\ Z < 2 EXP 64 /\
      b2 = bitval (2 EXP 64 <= l0 + Z) /\
      b3 = bitval (2 EXP 64 <= h0 + b2) /\
      s2 = (l0 + Z) MOD 2 EXP 64 /\
      s3 = (h0 + b2) MOD 2 EXP 64
      ==> s2 + 2 EXP 64 * s3 + 2 EXP (2 * 64) * b3 =
          2 EXP 64 * h0 + l0 + Z`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `l0 + Z < 2 * 2 EXP 64` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `b2 <= 1` ASSUME_TAC THENL
   [UNDISCH_TAC `b2 = bitval (2 EXP 64 <= l0 + Z)` THEN
    REWRITE_TAC[bitval] THEN COND_CASES_TAC THEN REWRITE_TAC[] THEN ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `h0 + b2 < 2 * 2 EXP 64` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  SUBGOAL_THEN `(l0 + Z) MOD 2 EXP 64 =
     (if l0 + Z < 2 EXP 64 then l0 + Z else (l0 + Z) - 2 EXP 64)` SUBST_ALL_TAC THENL
   [MATCH_MP_TAC MOD_CASES THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
  SUBGOAL_THEN `(h0 + b2) MOD 2 EXP 64 =
     (if h0 + b2 < 2 EXP 64 then h0 + b2 else (h0 + b2) - 2 EXP 64)` SUBST_ALL_TAC THENL
   [MATCH_MP_TAC MOD_CASES THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
  ASM_REWRITE_TAC[] THEN REWRITE_TAC[bitval] THEN
  REPEAT COND_CASES_TAC THEN ASM_REWRITE_TAC[] THEN
  REPEAT (POP_ASSUM MP_TAC) THEN ARITH_TAC);;

(* ------------------------------------------------------------------------- *)
(* Report: every theorem must close with no hypotheses and the standard mask. *)
(* ------------------------------------------------------------------------- *)

let accum_theorems = [
  ("ADD_CARRY_BITVAL", ADD_CARRY_BITVAL);
  ("MADD_ACC_FOLD_STATEFREE", MADD_ACC_FOLD_STATEFREE);
];;

List.iter (fun (name, th) ->
  Printf.printf "%s hyps=%d stamp=[%s]\n%!"
    name (List.length (hyp th))
    (String.concat "; " (List.map string_of_int (stamp_of th))))
  accum_theorems;;

check_axioms ();;

let standard_mask th = stamp_of th = [1; 2; 3];;

if List.for_all (fun (_, th) -> hyp th = []) accum_theorems
then (if List.for_all (fun (_, th) -> standard_mask th) accum_theorems
      then Printf.printf "===ACCUM_CLOSURE_OK===\n%!"
      else failwith "ACCUM_CLOSURE: a theorem carries an axiom outside [ETA_AX; SELECT_AX; INFINITY_AX]")
else failwith "ACCUM_CLOSURE: a theorem retained hypotheses";;
