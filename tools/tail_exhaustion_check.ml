(* tools/tail_exhaustion_check.ml — the shorter operand's high limbs are zero.
 *
 * This is the `TailExhaustion` obligation the arithmetic lowering emits for a
 * tail phase: on the a-tail the b operand has no limbs beyond `n`, so
 * `highdigits b j = 0` for every `j >= n` (and symmetrically for `a`).  It is a
 * fact to *prove*, not assume.  Run after the s2n-bignum base is loaded (the
 * benchmark preamble defines `highdigits` and `HIGHDIGITS_ZERO`):
 *
 *   ~/.bench/s2n-bignum-bench/objfiles$ TAIL_EXE   (the base preamble + this)
 *)
let TAIL_EXHAUSTION = prove
 (`!a n j:num. a < 2 EXP (64 * n) /\ n <= j ==> highdigits a j = 0`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  MATCH_MP_TAC HIGHDIGITS_ZERO THEN
  TRANS_TAC LTE_TRANS `2 EXP (64 * n)` THEN
  ASM_REWRITE_TAC[] THEN
  REWRITE_TAC[LE_EXP] THEN
  ASM_ARITH_TAC);;

Printf.printf "TAIL_EXHAUSTION hyps=%d\n%!" (List.length (hyp TAIL_EXHAUSTION));;
Printf.printf "===KERNEL_TAIL_OK===\n%!";;
