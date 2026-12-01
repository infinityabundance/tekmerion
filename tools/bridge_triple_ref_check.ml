open Hol_lib;;
open Hol_loader;;
(* tools/bridge_triple_ref_check.ml -- verify the new tripling-route lemmas in
 * the FULL word environment (base.ml + Cadical + csat_lib + bridge.ml).  The
 * pure hol_lib fast harness lacks ref_add/ADD_REF_VAL, so this driver is run
 * from the repository root with HOLLIGHT_LOAD_PATH pointing at the s2n-bignum
 * tree (so `needs "arm/proofs/base.ml"` resolves).  Every new lemma must have
 * zero hypotheses. *)

needs "arm/proofs/base.ml";;
needs "Cadical/dimacs.ml";;
needs "Cadical/cnf.ml";;
needs "Cadical/ldrup.ml";;
needs "tools/csat_lib.ml";;
needs "tools/bridge.ml";;
needs "tools/bridge_triple_ref.ml";;

Printf.printf "EXP_HALF hyps=%d\n%!" (List.length (hyp EXP_HALF));;
Printf.printf "REF_NORM_VAL hyps=%d\n%!" (List.length (hyp REF_NORM_VAL));;
Printf.printf "TRIPLE_MOD_ADD hyps=%d\n%!" (List.length (hyp TRIPLE_MOD_ADD));;
Printf.printf "TRIPLE_REF_VAL hyps=%d\n%!" (List.length (hyp TRIPLE_REF_VAL));;
Printf.printf "TRIPLE_REF_VAL_WORD hyps=%d\n%!" (List.length (hyp TRIPLE_REF_VAL_WORD));;
Printf.printf "RAW_TRIPLE_MOD_ADD hyps=%d\n%!" (List.length (hyp RAW_TRIPLE_MOD_ADD));;
Printf.printf "TRIPLE_RAW_VAL_WORD hyps=%d\n%!" (List.length (hyp TRIPLE_RAW_VAL_WORD));;
Printf.printf "TRIPLE_REF_CHECKS_DONE\n%!";;
