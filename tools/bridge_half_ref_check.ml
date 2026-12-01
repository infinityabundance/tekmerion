open Hol_lib;;
open Hol_loader;;
(* tools/bridge_half_ref_check.ml -- verify the new halving-route lemmas in the
 * FULL word environment (base.ml + Cadical + csat_lib + bridge.ml + the
 * already-proven bridge_half.ml).  The pure hol_lib fast harness lacks
 * ref_add/ADD_REF_VAL and HALF_RESIDUE, so this driver is run from the
 * repository root with HOLLIGHT_LOAD_PATH pointing at the s2n-bignum tree (so
 * `needs "arm/proofs/base.ml"` resolves).  Every new lemma must have zero
 * hypotheses. *)

needs "arm/proofs/base.ml";;
needs "Cadical/dimacs.ml";;
needs "Cadical/cnf.ml";;
needs "Cadical/ldrup.ml";;
needs "tools/csat_lib.ml";;
needs "tools/bridge.ml";;
needs "tools/bridge_half_compat.ml";;
needs "tools/bridge_half.ml";;
needs "tools/bridge_half_ref.ml";;

Printf.printf "DIV2_EVEN hyps=%d\n%!" (List.length (hyp DIV2_EVEN));;
Printf.printf "DIV2_ODD_ADD hyps=%d\n%!" (List.length (hyp DIV2_ODD_ADD));;
Printf.printf "ODD_POS hyps=%d\n%!" (List.length (hyp ODD_POS));;
Printf.printf "INVERSE_MOD_2 hyps=%d\n%!" (List.length (hyp INVERSE_MOD_2));;
Printf.printf "ODD_DOUBLE_COMPAT hyps=%d\n%!" (List.length (hyp ODD_DOUBLE));;
Printf.printf "HALF_RESIDUE_LOADED hyps=%d\n%!" (List.length (hyp HALF_RESIDUE));;
Printf.printf "AND_NEG_ONE hyps=%d\n%!" (List.length (hyp AND_NEG_ONE));;
Printf.printf "VAL_AND_NEG_LSB hyps=%d\n%!" (List.length (hyp VAL_AND_NEG_LSB));;
Printf.printf "VAL_HALF_PW hyps=%d\n%!" (List.length (hyp VAL_HALF_PW));;
Printf.printf "HALF_REF_VAL_WORD hyps=%d\n%!" (List.length (hyp HALF_REF_VAL_WORD));;
Printf.printf "HALF_REF_CHECKS_DONE\n%!";;
