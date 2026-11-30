(* P3 demo: one CERTCUT-style intermediate lemma, kernel-checked and used.

   The original statement is not changed.  A cutpoint lemma is proved on its
   own, then used to close the original; both are `prove`, hence both are
   kernel-checked.  This is a minimal demonstration of the mechanism, on
   `num`, not yet on a machine-code obligation.
*)

(* The cutpoint: a general fact that the original goal does not state. *)
let certcut_cutpoint = prove (`!z:num. z + z = 2 * z`, ARITH_TAC);;

(* The original statement, unchanged. *)
let certcut_goal = `!x:num y:num. (x + y) + (x + y) = 2 * (x + y)`;;

let certcut_thm =
  prove (certcut_goal, REPEAT GEN_TAC THEN REWRITE_TAC [certcut_cutpoint]);;

let () =
  if not (aconv (concl certcut_thm) certcut_goal) then begin
    print_endline "CERTCUT_CUTPOINT_FAIL conclusion changed";
    exit 1
  end;
  (* The cutpoint must be a theorem in its own right, not an assumption. *)
  if List.length (hyp certcut_thm) <> 0 then begin
    print_endline "CERTCUT_CUTPOINT_FAIL hypotheses remain";
    exit 1
  end;
  print_endline "CERTCUT_CUTPOINT_OK";;
