needs "common/bignum.ml";;
let obj = define "demo";;
let ARM_MK_EXEC_RULE = ...;;
let OTHER_LEMMA = prove(`T`, REWRITE_TAC[]);;
let proofdag_inf_begin_demo = inference_count ();;
let proofdag_begin_demo = proof_record_begin ();;
let DEMO_CORRECT = time prove
 (`!x. x = x`,
  GEN_TAC THEN REFL_TAC);;
let proofdag_export_demo = proof_export "DEMO_CORRECT" DEMO_CORRECT;;
Printf.printf "PROOF_INF_BODY %d\n%!" (inference_count () - proofdag_inf_begin_demo);;
Printf.printf "PROOF_DAG_NODES %d\n%!" (proof_node_count ());;
let NEXT_THM = prove(`T`, REWRITE_TAC[]);;
