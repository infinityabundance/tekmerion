(* P2: a minimal step-level proof controller for HOL Light.

   The controller owns the goalstack and applies one tactic per step.  The
   *creative* decisions are supplied by a provider: given the current goal
   list, it returns a name and a tactic for the head goal.  After each step the
   controller records the per-step channel — goals before/after, hypotheses on
   the head goal, conclusion size and CPU time — as one JSON line.

   Fail-closed: a tactic that raises is not caught.  The controller is a driver
   for already-chosen tactics, not a search.

   This matches the pinned image's subgoal package, where the state is
   `(meta, goal list, justification)` and a `goal` is `(string * thm) list * term`.

   Load in a HOL Light session with `loadt "tools/step_controller.ml";;`.
*)

let step_controller_log_default (s : string) : unit = print_endline s;;

(* The current subgoal list, or [] when the proof is complete. *)
let step_controller_goals () : goal list =
  match p () with
  | (_, gls, _) :: _ -> gls
  | [] -> [];;

let step_controller_concl_bytes (g : goal) : int =
  String.length (string_of_term (snd g));;

let step_controller
    ?(log : string -> unit = step_controller_log_default)
    (provider : goal list -> string * tactic)
    (goal_term : term) : thm =
  ignore (g goal_term);
  let step = ref 0 in
  let rec loop () =
    match step_controller_goals () with
    | [] -> ()
    | gs ->
      let head = List.hd gs in
      let before = List.length gs in
      let name, tac = provider gs in
      let started = Sys.time () in
      ignore (e tac);
      let elapsed = Sys.time () -. started in
      incr step;
      let after = List.length (step_controller_goals ()) in
      log
        (Printf.sprintf
           "{\"step\":%d,\"tactic\":\"%s\",\"goals_before\":%d,\"goals_after\":%d,\"hyps\":%d,\"concl_bytes\":%d,\"elapsed_cpu_s\":%.6f}"
           !step name before after (List.length (fst head))
           (step_controller_concl_bytes head) elapsed);
      loop ()
  in
  loop ();
  top_thm ();;
