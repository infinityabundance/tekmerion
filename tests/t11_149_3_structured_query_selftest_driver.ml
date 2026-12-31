(* Driver for tests/t11_149_3_structured_query_selftest.sh.
 *
 * The shell script prepends tests/bridge_cmul_cert_shim.ml and the block
 * between BEGIN/END CMR_CERT_STANDALONE in tools/bridge_cmul.ml, so every
 * assertion runs inside the real HOL Light kernel.  All terms are abstract
 * variables and small constants; no task, register, modulus or atom name
 * appears.
 *
 * Checks:
 *   (a) SHA-256 known vectors (pure OCaml digest);
 *   (b) the record facility is inert when disabled (no file, no sequence
 *       advance, no output channel);
 *   (c) enabled records preserve full exact coefficient strings (a >200-digit
 *       coefficient is not truncated), canonical atom ids, premise identities,
 *       goal form, matrix dimensions, elimination rank/rows/cols, pivots and a
 *       deterministic 64-hex context digest across identical queries;
 *   (d) outcome classes: certificate_found, rational_infeasible (with the
 *       reduced equality-elimination infeasibility) and inconclusive (simplex
 *       budget exhaustion), and the countermodel on/off toggle leaves the
 *       outcome unchanged;
 *   (e) re-disabling the facility is inert again.
 *)

open Hol_lib;;

let failures = ref 0;;
let checks = ref 0;;

let check name cond =
  incr checks;
  if cond then Printf.printf "OK %s\n%!" name
  else begin
    Printf.printf "FAIL %s\n%!" name;
    incr failures
  end;;

let contains sub s =
  let n1 = String.length sub and n2 = String.length s in
  if n1 = 0 then true
  else if n1 > n2 then false
  else begin
    let found = ref false in
    for k = 0 to n2 - n1 do
      if not !found && String.sub s k n1 = sub then found := true
    done;
    !found
  end;;

let starts_with p s =
  let len = String.length p in
  String.length s >= len && String.sub s 0 len = p;;

let read_lines path =
  let ic = open_in path in
  let rec go acc =
    match (try Some (input_line ic) with End_of_file -> None) with
    | Some l -> go (l :: acc)
    | None -> close_in ic; List.rev acc in
  go [];;

let last_line lines = List.nth lines (List.length lines - 1);;

let after needle s =
  let n1 = String.length needle and n2 = String.length s in
  let found = ref (-1) in
  if n1 <= n2 then
    for k = 0 to n2 - n1 do
      if !found < 0 && String.sub s k n1 = needle then found := k + n1
    done;
  if !found < 0 then None else Some (String.sub s !found (n2 - !found));;

let extract_string_field key line =
  let needle = "\"" ^ key ^ "\":" in
  match after needle line with
  | None -> None
  | Some rest ->
      let len = String.length rest in
      if len < 2 || rest.[0] <> '"' then None
      else begin
        let b = Buffer.create 64 in
        let i = ref 1 in
        let finished = ref false in
        while !i < len && not !finished do
          let c = rest.[!i] in
          if c = '\\' && !i + 1 < len then begin
            Buffer.add_char b rest.[!i + 1];
            i := !i + 2
          end else if c = '"' then finished := true
          else begin
            Buffer.add_char b c;
            incr i
          end
        done;
        if !finished then Some (Buffer.contents b) else None
      end;;

let extract_int_field key line =
  let needle = "\"" ^ key ^ "\":" in
  match after needle line with
  | None -> None
  | Some rest ->
      let len = String.length rest in
      let i = ref 0 in
      while !i < len && rest.[!i] >= '0' && rest.[!i] <= '9' do incr i done;
      if !i = 0 then None
      else Some (int_of_string (String.sub rest 0 !i));;

let extract_digest line =
  match after "\"context_sha256\":\"" line with
  | Some rest when String.length rest >= 64 ->
      Some (String.sub rest 0 64)
  | _ -> None;;

let is_lower_hex c = (c >= '0' && c <= '9') || (c >= 'a' && c <= 'f');;
let hex64 s =
  String.length s = 64 &&
  (let ok = ref true in
   String.iter (fun c -> if not (is_lower_hex c) then ok := false) s;
   !ok);;

let var name = mk_var(name, `:int`);;
let lit k = bridge_int_lit k;;
let le a b = BRIDGE_INT_LE a b;;
let eq a b = mk_eq(a,b);;
let num k = Num.num_of_int k;;

let run_cert ths goal =
  try (Some (cmr_linear_cert_prove ths goal), "")
  with Failure s -> (None, s);;

let stamp_ok th =
  List.for_all (fun s -> List.mem s [1;2;3]) (stamp_of th);;

let qlog_path =
  try Sys.getenv "T11_149_3_QLOG" with Not_found -> "";;

(* ------------------------------------------------------------------------- *)
(* SHA-256 vectors and initial disabled state                                *)
(* ------------------------------------------------------------------------- *)

let () =
  check "qlog: test path provided" (qlog_path <> "");
  check "sha256: empty string vector"
    (cmr_sha256_hex "" =
     "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
  check "sha256: abc vector"
    (cmr_sha256_hex "abc" =
     "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
  check "sha256: pangram vector"
    (cmr_sha256_hex "The quick brown fox jumps over the lazy dog" =
     "d7a8fbb307d7809469ca9abcb0082e4f8d5651e46d3cdb762d02d0bf37c9e592");

  check "disabled: facility starts inert"
    (!cmr_qlog_path = "" && !cmr_qlog_channel = None && !cmr_qlog_seq = 0);
  let dx = var "dxq" and dy = var "dyq" in
  let dths = [ASSUME (eq dx dy); ASSUME (le (lit (num 0)) dx)] in
  let dgoal = le dy (lit (num 0)) in
  cmr_cert_eq_basis_cache_clear ();
  let (dr, _) = run_cert dths dgoal in
  check "disabled: query executes unchanged" (dr = None);
  check "disabled: no sequence/channel activity"
    (!cmr_qlog_seq = 0 && !cmr_qlog_channel = None && !cmr_qlog_path = "");
  check "disabled: no query log file created"
    (not (Sys.file_exists qlog_path));;

(* ------------------------------------------------------------------------- *)
(* Enable records and check exact/canonical/lossless fields                  *)
(* ------------------------------------------------------------------------- *)

let () =
  cmr_stat_enabled := true;
  cmr_elim_stats_enabled := false;
  cmr_cert_eq_elim_enabled := true;
  cmr_cert_countermodel_enabled := true;
  cmr_qlog_set_path qlog_path;
  check "enabled: path installed"
    (!cmr_qlog_path = qlog_path && cmr_qlog_on ());

  let bx = var "bqx" and by = var "bqy" in
  let big = Num.add_num (Num.power_num (num 10) (num 200)) (num 7) in
  let big_s = Num.string_of_num big in
  let bx_mul = mk_binop bridge_int_mul_tm (lit big) bx in
  let ths1 = [ASSUME (eq bx_mul by); ASSUME (le (lit (num 0)) bx)] in
  let goal1 = le (lit (num 0)) by in
  cmr_stat_reset ();
  cmr_cert_eq_basis_cache_clear ();
  let (r1, _) = run_cert ths1 goal1 in
  check "big coefficient query succeeds" (r1 <> None);
  check "big coefficient query kernel-checked"
    (match r1 with
     | Some th ->
         hyp th = [] &&
         aconv (concl th) (bridge_mk_imps ths1 goal1) &&
         stamp_ok th
     | None -> false);

  let lines1 = read_lines qlog_path in
  check "record: one line written" (List.length lines1 = 1);
  let rec1 = last_line lines1 in
  check "record: kind and version"
    (contains "\"kind\":\"cmr_cert_query\"" rec1 &&
     contains "\"version\":\"T11.149.3.v1\"" rec1);
  check "record: sequence starts at 0" (extract_int_field "seq" rec1 = Some 0);
  check "record: outcome certificate_found"
    (extract_string_field "outcome" rec1 = Some "certificate_found");
  check "record: base outcome found via equality elimination"
    (extract_string_field "base_outcome" rec1 = Some "found_elim");
  check "record: exact full big coefficient string preserved"
    (String.length big_s > 200 &&
     contains ("\"coeff\":\"" ^ big_s ^ "\"") rec1 &&
     contains big_s rec1);
  check "record: premise identities present"
    (extract_int_field "premise_count" rec1 = Some 2 &&
     contains "\"premises\":[{\"id\":0,\"term\":" rec1 &&
     contains "{\"id\":1,\"term\":" rec1);
  check "record: stable canonical atom ids"
    (extract_int_field "atom_count" rec1 = Some 2 &&
     contains "\"atoms\":[{\"id\":0,\"term\":" rec1 &&
     contains "{\"id\":1,\"term\":" rec1 &&
     contains "\"solver_atoms\":[" rec1);
  check "record: equality/inequality forms lossless"
    (extract_int_field "equality_count" rec1 = Some 1 &&
     extract_int_field "inequality_count" rec1 = Some 1 &&
     contains "\"equalities\":[{\"index\":0,\"term\":" rec1 &&
     contains "\"inequalities\":[{\"index\":0,\"term\":" rec1 &&
     contains "\"goal_form\":{\"const\":" rec1 &&
     contains "\"negated_goal_form\":{\"const\":" rec1);
  check "record: matrix dimensions"
    (extract_int_field "rows" rec1 = Some 3 &&
     extract_int_field "cols" rec1 = Some 4);
  check "record: elimination rank/rows/cols and pivots"
    (contains "\"rank\":1" rec1 &&
     contains "\"basis_rows\":1" rec1 &&
     contains "\"basis_cols\":1" rec1 &&
     contains "\"status\":\"success\"" rec1 &&
     contains "\"has_reduced\":true" rec1 &&
     (match extract_int_field "lp_calls" rec1 with Some k -> k >= 1 | None -> false) &&
     (match extract_int_field "lp_pivots" rec1 with Some k -> k >= 1 | None -> false));
  (match extract_digest rec1 with
   | Some d -> check "record: context digest is 64 lowercase hex" (hex64 d)
   | None -> check "record: context digest is 64 lowercase hex" false);

  (* Identical context after cache clear: identical digest, next sequence. *)
  cmr_cert_eq_basis_cache_clear ();
  let (r2, _) = run_cert ths1 goal1 in
  check "repeat query succeeds" (r2 <> None);
  let lines2 = read_lines qlog_path in
  check "repeat: second record written" (List.length lines2 = 2);
  let rec2 = last_line lines2 in
  check "repeat: sequence increments deterministically"
    (extract_int_field "seq" rec2 = Some 1);
  check "repeat: context digest deterministic"
    (match extract_digest rec1, extract_digest rec2 with
     | Some d1, Some d2 -> d1 = d2
     | _ -> false);
  check "repeat: atoms/forms identical across repeats"
    (match after "\"atoms\":" rec1, after "\"atoms\":" rec2 with
     | Some a, Some b -> contains a b && contains b a
     | _ -> false);;

(* ------------------------------------------------------------------------- *)
(* Outcome class: rational infeasible via reduced equality elimination       *)
(* ------------------------------------------------------------------------- *)

let () =
  let rx = var "rxq" and ry = var "ryq" in
  let rths = [ASSUME (eq rx ry); ASSUME (le (lit (num 0)) rx)] in
  let rgoal = le ry (lit (num 0)) in
  cmr_stat_reset ();
  cmr_cert_eq_basis_cache_clear ();
  let (rr, rmsg) = run_cert rths rgoal in
  let cm_on_checked = !cmr_stat_elim_cm_checked in
  let cm_on_valid = !cmr_stat_elim_cm_valid in
  let cm_on_invalid = !cmr_stat_elim_cm_invalid in
  let full_skipped = !cmr_stat_elim_full_skipped in
  let lp_calls = !cmr_stat_lp_calls in
  check "rational infeasible: refusal is NOMATCH"
    (rr = None && starts_with "CMR_CERT_NOMATCH" rmsg);
  check "rational infeasible: reduced elimination skipped full solve"
    (full_skipped >= 1 && lp_calls = 1);
  check "rational infeasible: countermodel validated when on"
    (cm_on_checked >= 1 && cm_on_valid >= 1 && cm_on_invalid = 0);
  let lines = read_lines qlog_path in
  let rec3 = last_line lines in
  check "record: outcome rational_infeasible"
    (extract_string_field "outcome" rec3 = Some "rational_infeasible");
  check "record: base outcome infeasible_elim"
    (extract_string_field "base_outcome" rec3 = Some "infeasible_elim");
  check "record: elimination reduced_infeasible with rank 1"
    (contains "\"status\":\"reduced_infeasible\"" rec3 &&
     contains "\"rank\":1" rec3 && contains "\"has_reduced\":true" rec3);
  check "record: one LP call and countermodel counted"
    (extract_int_field "lp_calls" rec3 = Some 1 &&
     contains "\"countermodel\":{\"enabled\":true,\"checked\":1,\"valid\":1}" rec3);

  (* Countermodel toggle off: identical outcome/refusal, no validation work. *)
  cmr_stat_reset ();
  cmr_cert_eq_basis_cache_clear ();
  cmr_cert_countermodel_enabled := false;
  let (rr_off, rmsg_off) = run_cert rths rgoal in
  cmr_cert_countermodel_enabled := true;
  let cm_off_checked = !cmr_stat_elim_cm_checked in
  check "countermodel off: same refusal"
    (rr_off = None && rmsg_off = rmsg);
  check "countermodel off: no countermodel validation counted"
    (cm_off_checked = 0);
  let rec_off = last_line (read_lines qlog_path) in
  check "countermodel off: record outcome unchanged and toggle recorded"
    (extract_string_field "outcome" rec_off = Some "rational_infeasible" &&
     contains "\"countermodel\":{\"enabled\":false,\"checked\":0,\"valid\":0}"
       rec_off);;

(* ------------------------------------------------------------------------- *)
(* Outcome class: inconclusive (simplex budget exhaustion)                   *)
(* ------------------------------------------------------------------------- *)

let () =
  let ix = var "ixq" and iy = var "iyq" in
  let iths = [ASSUME (le (lit (num 0)) ix)] in
  let igoal = le (lit (num 0)) iy in
  let saved_budget = !cmr_cert_lp_max_iterations in
  cmr_cert_lp_max_iterations := 0;
  cmr_cert_eq_elim_enabled := false;
  cmr_cert_eq_basis_cache_clear ();
  let (ri, imsg) = run_cert iths igoal in
  cmr_cert_lp_max_iterations := saved_budget;
  cmr_cert_eq_elim_enabled := true;
  check "inconclusive: refusal mentions budget"
    (ri = None && contains "budget" imsg);
  let rec4 = last_line (read_lines qlog_path) in
  check "record: outcome inconclusive"
    (extract_string_field "outcome" rec4 = Some "inconclusive" &&
     extract_string_field "base_outcome" rec4 = Some "inconclusive");
  check "record: inconclusive detail mentions budget"
    (match extract_string_field "outcome_detail" rec4 with
     | Some s -> contains "budget" s
     | None -> false);
  check "record: budget exhaustion completed zero pivots"
    (extract_int_field "lp_pivots" rec4 = Some 0);;

(* ------------------------------------------------------------------------- *)
(* Re-disabled facility is inert again                                       *)
(* ------------------------------------------------------------------------- *)

let () =
  let before = List.length (read_lines qlog_path) in
  let seq_before = !cmr_qlog_seq in
  cmr_qlog_set_path "";
  check "re-disabled: path cleared and channel closed"
    (!cmr_qlog_path = "" && !cmr_qlog_channel = None);
  let x = var "dxq2" and y = var "dyq2" in
  let ths = [ASSUME (eq x y); ASSUME (le (lit (num 0)) x)] in
  let goal = le y (lit (num 0)) in
  cmr_cert_eq_basis_cache_clear ();
  let (r, _) = run_cert ths goal in
  check "re-disabled: query executes" (r = None);
  check "re-disabled: sequence unchanged"
    (!cmr_qlog_seq = seq_before && !cmr_qlog_channel = None);
  check "re-disabled: no new record written"
    (List.length (read_lines qlog_path) = before);
  check "records: bounded deterministic sequence"
    (!cmr_qlog_seq = before && before >= 4);
  Printf.printf
    "T11_149_3_CASE records=%d seq=%d outcome_classes=certificate_found,rational_infeasible,inconclusive\n%!"
    before !cmr_qlog_seq;
  Printf.printf
    "T11_149_3_QUERY_KERNEL checks=%d failures=%d\n%!" !checks !failures;;
