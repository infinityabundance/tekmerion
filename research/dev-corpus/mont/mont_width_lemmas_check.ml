(* mont_width_lemmas_check.ml -- report and axiom check for the ten
   width-parametric Montgomery helper lemmas.

   Linked against Mont_width_lemmas (research/dev-corpus/shared/
   mont_width_lemmas.ml) and the approved X25_prelude_arm + X25_defs modules;
   run through research/dev-corpus/mont/run_mont_width_lemmas_check.sh under
   tools/cap.sh.  Every theorem must have no hypotheses and the standard
   axiom mask [1;2;3] (ETA_AX, SELECT_AX, INFINITY_AX). *)

open Hol_lib;;
open X25_prelude_arm;;
open X25_defs;;
open Mont_width_lemmas;;

let width_theorems = [
  ("WEIGHTED_WORDLIST_WIDTH", WEIGHTED_WORDLIST_WIDTH);
  ("SUM_WORD_LT_R_WIDTH", SUM_WORD_LT_R_WIDTH);
  ("SELECT_SUM_WIDTH", SELECT_SUM_WIDTH);
  ("TELESCOPE_ADD_WIDTH", TELESCOPE_ADD_WIDTH);
  ("TELESCOPE_PROD_WIDTH", TELESCOPE_PROD_WIDTH);
  ("EQ_TO_MONT_WIDTH", EQ_TO_MONT_WIDTH);
  ("T_LT_2P_WIDTH", T_LT_2P_WIDTH);
  ("TV_REASSOC_WIDTH", TV_REASSOC_WIDTH);
  ("TELESCOPE_ADD_COMPOSITION_WIDTH", TELESCOPE_ADD_COMPOSITION_WIDTH);
  ("TELESCOPE_PROD_COMPOSITION_WIDTH", TELESCOPE_PROD_COMPOSITION_WIDTH);
];;

List.iter (fun (name, th) ->
  Printf.printf "%s hyps=%d mask=[%s] statement=%s\n%!"
    name (List.length (hyp th))
    (String.concat "," (List.map string_of_int (stamp_of th)))
    (string_of_term (concl th)))
  width_theorems;;

check_axioms ();;

let standard_mask th = stamp_of th = [1; 2; 3];;

if List.length width_theorems = 10
   && List.for_all (fun (_, th) -> hyp th = [] && standard_mask th)
        width_theorems
then Printf.printf "===MONT_WIDTH_LEMMAS_OK (count=%d)===\n%!"
       (List.length width_theorems)
else failwith "MONT_WIDTH_LEMMAS: hypothesis, count or axiom mask mismatch";;
