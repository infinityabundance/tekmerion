open Hol_lib;;
open Hol_loader;;
(* tools/bridge_signed_check.ml -- verify the signed mixed-width / Karatsuba
 * lemmas in the FULL word environment (arm/proofs/base.ml).  Run from the
 * repository root with HOLLIGHT_LOAD_PATH pointing at the s2n-bignum tree.
 * Every lemma must have zero hypotheses. *)

needs "arm/proofs/base.ml";;
needs "tools/bridge_signed.ml";;

Printf.printf "BRIDGE_UMULL32_LIFT hyps=%d\n%!" (List.length (hyp BRIDGE_UMULL32_LIFT));;
Printf.printf "BRIDGE_SHL33_MOD hyps=%d\n%!" (List.length (hyp BRIDGE_SHL33_MOD));;
Printf.printf "BRIDGE_WORD_SPLIT32 hyps=%d\n%!" (List.length (hyp BRIDGE_WORD_SPLIT32));;
Printf.printf "BRIDGE_SQR2_DIAGONAL hyps=%d\n%!" (List.length (hyp BRIDGE_SQR2_DIAGONAL));;
Printf.printf "BRIDGE_SQR2_SPLIT hyps=%d\n%!" (List.length (hyp BRIDGE_SQR2_SPLIT));;
Printf.printf "BRIDGE_BORROW_TELESCOPE hyps=%d\n%!" (List.length (hyp BRIDGE_BORROW_TELESCOPE));;
Printf.printf "BRIDGE_BORROW_MAGNITUDE hyps=%d\n%!" (List.length (hyp BRIDGE_BORROW_MAGNITUDE));;
Printf.printf "BRIDGE_KARATSUBA_RECOMBINE hyps=%d\n%!" (List.length (hyp BRIDGE_KARATSUBA_RECOMBINE));;
Printf.printf "BRIDGE_KARATSUBA_RECOMBINE_POW2 hyps=%d\n%!" (List.length (hyp BRIDGE_KARATSUBA_RECOMBINE_POW2));;
Printf.printf "BRIDGE_SIGN_MAGNITUDE_DIFF hyps=%d\n%!" (List.length (hyp BRIDGE_SIGN_MAGNITUDE_DIFF));;
Printf.printf "BRIDGE_SIGN_REGISTER hyps=%d\n%!" (List.length (hyp BRIDGE_SIGN_REGISTER));;
Printf.printf "BRIDGE_SIGN_MAGNITUDE_PRODUCT hyps=%d\n%!" (List.length (hyp BRIDGE_SIGN_MAGNITUDE_PRODUCT));;
Printf.printf "BRIDGE_KARATSUBA_PRODUCT hyps=%d\n%!" (List.length (hyp BRIDGE_KARATSUBA_PRODUCT));;
Printf.printf "BRIDGE_SIGNED_PRODUCT_EXPANSION hyps=%d\n%!" (List.length (hyp BRIDGE_SIGNED_PRODUCT_EXPANSION));;
Printf.printf "BRIDGE_SIGN_FACTOR_LINEAR hyps=%d\n%!" (List.length (hyp BRIDGE_SIGN_FACTOR_LINEAR));;
Printf.printf "BRIDGE_SIGN_XOR_FACTOR hyps=%d\n%!" (List.length (hyp BRIDGE_SIGN_XOR_FACTOR));;
Printf.printf "BRIDGE_KARATSUBA_RECONSTRUCTION hyps=%d\n%!" (List.length (hyp BRIDGE_KARATSUBA_RECONSTRUCTION));;
Printf.printf "BRIDGE_SIGNED_CHECKS_DONE\n%!";;
