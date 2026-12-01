open Hol_lib;;
open Hol_loader;;
(* tools/bridge_d2.ml — the two-sided (wrap) residue fold for moduli with 2*p > E.
 *
 * Prepared, kernel-checked, but NOT yet wired into a close. Kept separate from
 * `tools/bridge.ml` (the LXXIII precedent of `tools/bridge_seeded.ml`) so that
 * `tools/bridge.ml` stays byte-identical and no recorded digests move until the
 * recogniser that consumes this lemma lands. See
 * `research/receipts/xcii1-d2-residue-lemma.md`.
 *
 * Why it exists: the folded additive residue close `ADD_RESIDUE_FOLD`
 * (`bridge.ml`) carries the premise `2 * p <= E`. That holds for p25519 and
 * p521 but FAILS for p256, p384, p256k1 and sm2 (p near the limb base, so
 * `2*p > E`). There the flat sum can carry out (`c8`), so the correction is a
 * subtract-with-borrow: with `S` the truncated sum, `c8` its carry-out and `Z`
 * the truncated difference (`Z + p = S`, plus `E` when `S < p` borrowed), the
 * machine writes `Z` when `c8` or the value did not borrow, else `S`. This is
 * the flat-sum lift of the word-level MOD_SUB_REF_A1/A2/MOD_KEEP_REF trio.
 *
 * Only core HOL lemmas are used (MOD_UNIQ, MOD_LT, MULT_CLAUSES, ADD_CLAUSES),
 * so this file can be inlined on its own.
 *)

let D2_RESIDUE_FOLD = prove
 (`!p M N S Z E (c8:bool).
    0 < p /\ p < E /\ M < p /\ N < p /\
    M + N = S + (if c8 then E else 0) /\ S < E /\
    Z + p = S + (if (S < p) then E else 0) /\ Z < E
    ==> (M + N) MOD p = (if (c8 \/ ~(S < p)) then Z else S)`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `M + N < 2 * p` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
  ASM_CASES_TAC `c8:bool` THENL
   [
     SUBGOAL_THEN `M + N = S + E` ASSUME_TAC THENL [ASM_REWRITE_TAC[] THEN ASM_ARITH_TAC; ALL_TAC] THEN
     SUBGOAL_THEN `S < p` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
     SUBGOAL_THEN `Z + p = M + N` ASSUME_TAC THENL [ASM_REWRITE_TAC[] THEN ASM_ARITH_TAC; ALL_TAC] THEN
     SUBGOAL_THEN `Z < p` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
     ASM_REWRITE_TAC[] THEN
     SUBGOAL_THEN `(S + E) MOD p = Z` ASSUME_TAC THENL
      [MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `1` THEN REWRITE_TAC[MULT_CLAUSES] THEN
       CONJ_TAC THENL [ASM_ARITH_TAC; ASM_REWRITE_TAC[]]; ALL_TAC] THEN
     ASM_REWRITE_TAC[];
     SUBGOAL_THEN `M + N = S` ASSUME_TAC THENL
      [ASM_REWRITE_TAC[ADD_CLAUSES] THEN ASM_ARITH_TAC; ALL_TAC] THEN
     ASM_CASES_TAC `S < p` THENL
      [
        SUBGOAL_THEN `S MOD p = S` ASSUME_TAC THENL
         [MATCH_MP_TAC MOD_LT THEN ASM_ARITH_TAC; ALL_TAC] THEN
        ASM_REWRITE_TAC[ADD_CLAUSES];
        SUBGOAL_THEN `Z + p = S` ASSUME_TAC THENL
         [ASM_REWRITE_TAC[ADD_CLAUSES] THEN ASM_ARITH_TAC; ALL_TAC] THEN
        SUBGOAL_THEN `Z < p` ASSUME_TAC THENL [ASM_ARITH_TAC; ALL_TAC] THEN
        ASM_REWRITE_TAC[ADD_CLAUSES] THEN
        SUBGOAL_THEN `S MOD p = Z` ASSUME_TAC THENL
         [MATCH_MP_TAC MOD_UNIQ THEN EXISTS_TAC `1` THEN REWRITE_TAC[MULT_CLAUSES] THEN
          CONJ_TAC THENL [ASM_ARITH_TAC; ASM_REWRITE_TAC[]]; ALL_TAC] THEN
        ASM_REWRITE_TAC[] ] ]);;
Printf.printf "D2_RESIDUE_FOLD hyps=%d\\n%!" (List.length (hyp D2_RESIDUE_FOLD));;
