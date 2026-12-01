open Hol_lib;;
open Hol_loader;;
(* tools/bridge_mul_check.ml -- verify the T2/T6 multiplication-route lemmas in
 * the FULL word environment (base.ml, which pulls in Library/words.ml,
 * Library/prime.ml + pocklington.ml for coprime/CONG, and common/bignum.ml for
 * bignum_of_wordlist).  Run from the repository root with HOLLIGHT_LOAD_PATH
 * pointing at the s2n-bignum tree (so `needs "arm/proofs/base.ml"` resolves).
 * Every lemma must have zero hypotheses. *)

needs "arm/proofs/base.ml";;
needs "tools/bridge_mul.ml";;

Printf.printf "DIV_LT_SELF hyps=%d\n%!" (List.length (hyp DIV_LT_SELF));;
Printf.printf "MUL_LIMB_REGROUP hyps=%d\n%!" (List.length (hyp MUL_LIMB_REGROUP));;
Printf.printf "MUL_PARTIAL_LIFT hyps=%d\n%!" (List.length (hyp MUL_PARTIAL_LIFT));;
Printf.printf "BIGNUM_OF_WORDLIST_LIMB_SUM hyps=%d\n%!" (List.length (hyp BIGNUM_OF_WORDLIST_LIMB_SUM));;
Printf.printf "LIMB_POLY_EXPAND hyps=%d\n%!" (List.length (hyp LIMB_POLY_EXPAND));;
Printf.printf "MOD_CANCEL_COPRIME hyps=%d\n%!" (List.length (hyp MOD_CANCEL_COPRIME));;
Printf.printf "BRIDGE_MUL_CHECKS_DONE\n%!";;
