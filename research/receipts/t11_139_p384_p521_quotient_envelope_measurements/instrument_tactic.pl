#!/usr/bin/perl
# Measurement-only instrumentation of a saved emitted CMUL tactic.
# Patches a scratch copy of the tactic so the residual quotient refusal point
# and the quotient-error candidate path print bounded, exact linear dumps.
# Does not touch tools/bridge_cmul.ml or any production source.
use strict; use warnings;

my ($infile, $outfile) = @ARGV;
die "usage: instrument_tactic.pl <in.tactic> <out.tactic>\n" unless $infile && $outfile;
open my $ifh, '<', $infile or die "open $infile: $!";
local $/;
my $src = <$ifh>; close $ifh;

my @reps;
sub rep { my ($what, $old, $new) = @_; push @reps, [$what, $old, $new]; }

my $helpers = <<'OCAML';
let cmr_dbg_budget = ref 30000
in
let cmr_dbg_line s =
  if !cmr_dbg_budget > 0 then begin
    decr cmr_dbg_budget; print_string s; flush stdout
  end
in
let cmr_dbg_trunc s =
  if String.length s > 400 then String.sub s 0 400 ^ "..." else s
in
let cmr_dbg_num_opt = function
  | None -> "none"
  | Some(v,_) -> Num.string_of_num v
in
let cmr_dbg_bounds_of tbl a =
  let (lo,hi) = cmr_tbl_find tbl a in
  (cmr_dbg_num_opt lo, cmr_dbg_num_opt hi)
in
let cmr_dbg_lf_string (xs,c) =
  let parts = List.map (fun (a,k) ->
      "(" ^ cmr_short a ^ ") * " ^ Num.string_of_num k) xs in
  String.concat " + " parts ^ " + const=" ^ Num.string_of_num c
in
let cmr_dbg_dump_rows tag rows =
  cmr_dbg_line ("DBG_ROWS_COUNT " ^ tag ^ " | " ^ string_of_int (List.length rows) ^ "\n");
  List.iteri (fun i (th,form) ->
      cmr_dbg_line ("DBG_ROW_INDEX | " ^ string_of_int i ^ "\n");
      cmr_dbg_line ("DBG_ROW_TH | " ^ cmr_dbg_trunc (string_of_term (concl th)) ^ "\n");
      let (xs,c) = form in
      List.iter (fun (a,k) ->
          cmr_dbg_line ("DBG_ROW_ATOM | " ^ cmr_short a ^ " | " ^ Num.string_of_num k ^ "\n")) xs;
      cmr_dbg_line ("DBG_ROW_CONST | " ^ Num.string_of_num c ^ "\n")) rows
in
let cmr_dbg_dump_full tag rows target_form residual bad free_atoms forced tbl atoms extra_facts =
  cmr_dbg_line ("DBG_REFUSAL_TAG | " ^ tag ^ " | bad=" ^ string_of_int (List.length bad) ^
                " | rows=" ^ string_of_int (List.length rows) ^
                " | residual_atoms=" ^ string_of_int (List.length (fst residual)) ^
                " | free=" ^ string_of_int (List.length free_atoms) ^ "\n");
  cmr_dbg_dump_rows "FULL" rows;
  let (txs,tc) = target_form in
  List.iter (fun (a,k) ->
      cmr_dbg_line ("DBG_TARGET_ATOM | " ^ cmr_short a ^ " | " ^ Num.string_of_num k ^ "\n")) txs;
  cmr_dbg_line ("DBG_TARGET_CONST | " ^ Num.string_of_num tc ^ "\n");
  let (rxs,rc) = residual in
  List.iter (fun (a,k) ->
      cmr_dbg_line ("DBG_RESIDUAL_ATOM | " ^ cmr_short a ^ " | " ^ Num.string_of_num k ^ "\n")) rxs;
  cmr_dbg_line ("DBG_RESIDUAL_CONST | " ^ Num.string_of_num rc ^ "\n");
  List.iter (fun (a,k) ->
      let (lo,hi) = cmr_dbg_bounds_of tbl a in
      cmr_dbg_line ("DBG_BAD | " ^ cmr_short a ^ " | coeff=" ^ Num.string_of_num k ^
                    " | lo=" ^ lo ^ " | hi=" ^ hi ^ "\n")) bad;
  List.iter (fun a ->
      let (lo,hi) = cmr_dbg_bounds_of tbl a in
      cmr_dbg_line ("DBG_FREE | " ^ cmr_short a ^ " | lo=" ^ lo ^ " | hi=" ^ hi ^ "\n")) free_atoms;
  List.iter (fun (a,v,_) ->
      cmr_dbg_line ("DBG_FORCED | " ^ cmr_short a ^ " | v=" ^ Num.string_of_num v ^ "\n")) forced;
  List.iter (fun a ->
      let (lo,hi) = cmr_dbg_bounds_of tbl a in
      cmr_dbg_line ("DBG_BOUND | " ^ cmr_short a ^ " | lo=" ^ lo ^ " | hi=" ^ hi ^ "\n")) atoms;
  List.iter (fun th ->
      cmr_dbg_line ("DBG_EXTRA | " ^ cmr_dbg_trunc (string_of_term (concl th)) ^ "\n")) extra_facts;
  List.iter (fun (a,_) ->
      let (lo,hi) = cmr_dbg_bounds_of tbl a in
      cmr_dbg_line ("DBG_RESIDUAL_BOUND | " ^ cmr_short a ^ " | lo=" ^ lo ^ " | hi=" ^ hi ^ "\n")) rxs
in
OCAML

rep("helpers_before_cmr_q_residual_bad",
    "let cmr_q_residual_bad target_form free_atoms rows pnum =\n",
    $helpers . "let cmr_q_residual_bad target_form free_atoms rows pnum =\n");

rep("close_entry_dump",
    "      let rows_plus = rows @ forced_rows in\n      let update_tbl_eq tb a v eqth =\n",
    "      let rows_plus = rows @ forced_rows in\n" .
    "      cmr_dbg_line (\"DBG_ENTRY rows=\" ^ string_of_int (List.length rows) ^\n" .
    "        \" rows_plus=\" ^ string_of_int (List.length rows_plus) ^\n" .
    "        \" forced=\" ^ string_of_int (List.length forced) ^\n" .
    "        \" atoms=\" ^ string_of_int (List.length atoms) ^\n" .
    "        \" free=\" ^ string_of_int (List.length free_atoms) ^ \"\\n\");\n" .
    "      let residual_entry = cmr_eliminate target_form (List.map snd rows_plus) free_atoms in\n" .
    "      let bad_entry = List.filter (fun (a,k) ->\n" .
    "          not (Num.eq_num (Num.mod_num k pnum) cmr_zero)) (fst residual_entry) in\n" .
    "      let bad_entry = List.filter (fun (a,_) ->\n" .
    "          not (List.exists (fun (a',_,_) -> aconv a a') forced)) bad_entry in\n" .
    "      cmr_dbg_dump_full \"ENTRY\" rows_plus target_form residual_entry bad_entry\n" .
    "        free_atoms forced tbl atoms extra_facts;\n" .
    "      let update_tbl_eq tb a v eqth =\n");

rep("solve_force_debug",
    "                  rows_acc := !rows_acc @ [(eqth, form)];\n" .
    "                  forced_acc := !forced_acc @ [(a,v,eqth)];\n" .
    "                  tbl_ref := update_tbl_eq !tbl_ref a v eqth;\n" .
    "                  progressed := true\n",
    "                  rows_acc := !rows_acc @ [(eqth, form)];\n" .
    "                  forced_acc := !forced_acc @ [(a,v,eqth)];\n" .
    "                  tbl_ref := update_tbl_eq !tbl_ref a v eqth;\n" .
    "                  cmr_dbg_line (\"DBG_SOLVE_FORCE | \" ^ cmr_short a ^\n" .
    "                    \" | v=\" ^ Num.string_of_num v ^\n" .
    "                    \" | rows=\" ^ string_of_int (List.length !rows_acc) ^ \"\\n\");\n" .
    "                  progressed := true\n");

rep("refusal_dump",
    "          else begin\n            let fmt_bad = String.concat \"; \"\n",
    "          else begin\n" .
    "            cmr_dbg_dump_full \"REFUSAL\" !rows_acc target_form residual bad\n" .
    "              free_atoms !forced_acc tbl_acc atoms extra_facts;\n" .
    "            let fmt_bad = String.concat \"; \"\n");

rep("qerr_entry_and_candidates",
    "  let (rows, tbl, forced) =\n" .
    "    cmr_q_quiet_pass \"cmr_q_quiet\" target_form free_atoms pnum atoms_all\n" .
    "      rows_in extra_facts tbl_in forced_in 48 in\n" .
    "  let candidates = cmr_q_quotient_candidates pnum rows in\n" .
    "  let rec try_cands = function\n" .
    "    | [] -> None\n" .
    "    | (q_atom, _, q_form) :: rest ->\n" .
    "        (try\n",
    "  let (rows, tbl, forced) =\n" .
    "    cmr_q_quiet_pass \"cmr_q_quiet\" target_form free_atoms pnum atoms_all\n" .
    "      rows_in extra_facts tbl_in forced_in 48 in\n" .
    "  cmr_dbg_line (\"DBG_QERR_QUIET rows_in=\" ^ string_of_int (List.length rows_in) ^\n" .
    "    \" | rows_out=\" ^ string_of_int (List.length rows) ^\n" .
    "    \" | forced_out=\" ^ string_of_int (List.length forced) ^ \"\\n\");\n" .
    "  List.iter (fun (a,v,_) ->\n" .
    "      cmr_dbg_line (\"DBG_QERR_QUIET_FORCED | \" ^ cmr_short a ^\n" .
    "        \" | v=\" ^ Num.string_of_num v ^ \"\\n\")) forced;\n" .
    "  let candidates = cmr_q_quotient_candidates pnum rows in\n" .
    "  cmr_dbg_line (\"DBG_QERR_CAND_COUNT | \" ^ string_of_int (List.length candidates) ^ \"\\n\");\n" .
    "  List.iter (fun (q_atom, sgn, q_form) ->\n" .
    "      cmr_dbg_line (\"DBG_QERR_CAND | \" ^ cmr_short q_atom ^\n" .
    "        \" | sign=\" ^ string_of_int sgn ^\n" .
    "        \" | form=\" ^ cmr_dbg_lf_string q_form ^ \"\\n\")) candidates;\n" .
    "  let rec try_cands = function\n" .
    "    | [] -> None\n" .
    "    | (q_atom, qsign, q_form) :: rest ->\n" .
    "        (try\n");

rep("qerr_ok_fail_none",
    "           let final = DISJ_CASES disj0 imp_neg imp_pos in\n" .
    "           Some final\n" .
    "         with Failure _ -> try_cands rest) in\n" .
    "  try_cands candidates\n",
    "           let final = DISJ_CASES disj0 imp_neg imp_pos in\n" .
    "           cmr_dbg_line (\"DBG_QERR_OK | \" ^ cmr_short q_atom ^\n" .
    "             \" | sign=\" ^ string_of_int qsign ^ \"\\n\");\n" .
    "           Some final\n" .
    "         with Failure s ->\n" .
    "           cmr_dbg_line (\"DBG_QERR_FAIL | \" ^ cmr_short q_atom ^\n" .
    "             \" | sign=\" ^ string_of_int qsign ^\n" .
    "             \" | exn=\" ^ cmr_dbg_trunc s ^ \"\\n\");\n" .
    "           try_cands rest) in\n" .
    "  let qres = try_cands candidates in\n" .
    "  (match qres with None -> cmr_dbg_line \"DBG_QERR_NONE\\n\" | Some _ -> ());\n" .
    "  qres\n");

rep("quiet_force_debug",
    "               | Some(v,eqth) ->\n" .
    "                   let rows' = cmr_q_add_forced rows a v eqth in\n" .
    "                   let tbl' = cmr_update_tbl_eq tbl a v eqth in\n" .
    "                   Some(rows', tbl', forced @ [(a,v,eqth)])\n",
    "               | Some(v,eqth) ->\n" .
    "                   cmr_dbg_line (\"DBG_QUIET_FORCE | \" ^ cmr_short a ^\n" .
    "                     \" | v=\" ^ Num.string_of_num v ^ \"\\n\");\n" .
    "                   let rows' = cmr_q_add_forced rows a v eqth in\n" .
    "                   let tbl' = cmr_update_tbl_eq tbl a v eqth in\n" .
    "                   Some(rows', tbl', forced @ [(a,v,eqth)])\n");

rep("branch_done_debug",
    "      let bad = cmr_q_residual_bad target_form free_atoms rows pnum in\n" .
    "      let bad = List.filter (fun a -> not (is_forced a)) bad in\n" .
    "      if bad = [] then (rows, tbl, forced)\n" .
    "      else begin\n",
    "      let bad = cmr_q_residual_bad target_form free_atoms rows pnum in\n" .
    "      let bad = List.filter (fun a -> not (is_forced a)) bad in\n" .
    "      if bad = [] then begin\n" .
    "        cmr_dbg_line (\"DBG_BRANCH_DONE | \" ^ label ^\n" .
    "          \" | forced=\" ^ string_of_int (List.length forced) ^\n" .
    "          \" | rows=\" ^ string_of_int (List.length rows) ^ \"\\n\");\n" .
    "        (rows, tbl, forced)\n" .
    "      end\n" .
    "      else begin\n");

rep("branch_force_debug",
    "        | Some(a,v,eqth) ->\n" .
    "            let rows' = cmr_q_add_forced rows a v eqth in\n" .
    "            let tbl' = cmr_update_tbl_eq tbl a v eqth in\n" .
    "            loop rows' tbl' (forced @ [(a,v,eqth)])\n",
    "        | Some(a,v,eqth) ->\n" .
    "            cmr_dbg_line (\"DBG_BRANCH_FORCE | \" ^ label ^\n" .
    "              \" | \" ^ cmr_short a ^ \" | v=\" ^ Num.string_of_num v ^ \"\\n\");\n" .
    "            let rows' = cmr_q_add_forced rows a v eqth in\n" .
    "            let tbl' = cmr_update_tbl_eq tbl a v eqth in\n" .
    "            loop rows' tbl' (forced @ [(a,v,eqth)])\n");

my $n = 0;
for my $r (@reps) {
  my ($what, $old, $new) = @$r;
  my $pos = index($src, $old);
  die "anchor missing: $what\n" if $pos < 0;
  my $pos2 = index($src, $old, $pos + length($old));
  die "anchor not unique: $what\n" if $pos2 >= 0;
  substr($src, $pos, length($old)) = $new;
  $n++;
}
open my $ofh, '>', $outfile or die "open $outfile: $!";
print $ofh $src; close $ofh;
print "instrumented $infile -> $outfile replacements=$n bytes=" . length($src) . "\n";
