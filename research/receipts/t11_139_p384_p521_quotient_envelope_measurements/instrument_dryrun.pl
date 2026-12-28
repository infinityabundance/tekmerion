#!/usr/bin/perl
# Measurement-only dry-run: add already-provable intermediate obligations and
# structural quotient candidates to a scratch tactic. Never touches repo sources.
use strict; use warnings;
my ($infile, $outfile) = @ARGV;
die "usage: instrument_dryrun.pl <in.tactic> <out.tactic>\n" unless $infile && $outfile;
open my $ifh, '<', $infile or die $!;
local $/; my $src = <$ifh>; close $ifh;

sub replace_once {
  my ($what, $old, $new) = @_;
  my $p = index($src, $old);
  die "anchor missing: $what\n" if $p < 0;
  my $p2 = index($src, $old, $p + length($old));
  die "anchor not unique: $what\n" if $p2 >= 0;
  substr($src, $p, length($old)) = $new;
}

my $dry_block = <<'OCAML';
      let exp_flat s =
        let b = Buffer.create (String.length s) in
        let last_space = ref false in
        String.iter (fun c ->
            let c' = if c = '\n' || c = '\t' then ' ' else c in
            if c' = ' ' then begin
              if not !last_space then Buffer.add_char b ' ';
              last_space := true
            end else begin
              Buffer.add_char b c'; last_space := false
            end) s;
        Buffer.contents b in
      let exp_has s sub =
        let n = String.length s and m = String.length sub in
        let rec go i = i + m <= n && (String.sub s i m = sub || go (i+1)) in
        go 0 in
      let exp_find sub =
        List.find_opt (fun a -> exp_has (exp_flat (string_of_term a)) sub) atoms in
      let exp_rows = ref rows_plus in
      let exp_extra = ref extra_facts in
      let exp_tbl = ref tbl in
      let exp_add_eq label sub v =
        match exp_find sub with
        | None -> ()
        | Some a ->
            let goal = mk_eq(a, bridge_int_lit v) in
            (try
               let th = cmr_q_prove_all ("dry_" ^ label) !exp_rows !exp_extra !exp_tbl goal in
               match bridge_lf_row_of_thm th with
               | Some f when not (cmr_lf_zero f) ->
                   exp_rows := !exp_rows @ [(th, f)];
                   cmr_dbg_line ("DRYRUN_ADD_EQ | " ^ label ^ "\n")
               | _ -> ()
             with Failure s ->
               cmr_dbg_line ("DRYRUN_FAIL_EQ | " ^ label ^ " | " ^ cmr_dbg_trunc s ^ "\n"))
      in
      let exp_add_sum_eq label s1 s2 v =
        match exp_find s1, exp_find s2 with
        | Some x, Some y ->
            let goal = mk_eq(mk_binop bridge_int_add_tm x y, bridge_int_lit v) in
            (try
               let th = cmr_q_prove_all ("dry_" ^ label) !exp_rows !exp_extra !exp_tbl goal in
               match bridge_lf_row_of_thm th with
               | Some f when not (cmr_lf_zero f) ->
                   exp_rows := !exp_rows @ [(th, f)];
                   cmr_dbg_line ("DRYRUN_ADD_SUM | " ^ label ^ "\n")
               | _ -> ()
             with Failure s ->
               cmr_dbg_line ("DRYRUN_FAIL_SUM | " ^ label ^ " | " ^ cmr_dbg_trunc s ^ "\n"))
        | _ -> ()
      in
      let exp_add_le label sub v =
        match exp_find sub with
        | None -> ()
        | Some a ->
            let goal = BRIDGE_INT_LE a (bridge_int_lit v) in
            (try
               let th = cmr_q_prove_all ("dry_" ^ label) !exp_rows !exp_extra !exp_tbl goal in
               exp_extra := !exp_extra @ [th];
               cmr_dbg_line ("DRYRUN_ADD_LE | " ^ label ^ "\n")
             with Failure s ->
               cmr_dbg_line ("DRYRUN_FAIL_LE | " ^ label ^ " | " ^ cmr_dbg_trunc s ^ "\n"))
      in
      exp_add_eq "carry_s30=0" "&(bitval carry_s30)" cmr_zero;
      exp_add_eq "carry_s63=0" "&(bitval carry_s63)" cmr_zero;
      exp_add_sum_eq "c51+c45=1" "&(bitval carry_s51)" "&(bitval carry_s45)" cmr_one;
      exp_add_eq "u45=0" "&(val (word_ushr sum_s45 9))" cmr_zero;
      exp_add_le "mulhi_s42<=510" "&(val mulhi_s42)" (Num.num_of_int 510);
      exp_add_le "sum_s45<=511" "&(val sum_s45)" (Num.num_of_int 511);
      exp_add_eq "c60=0" "&(bitval carry_s60)" cmr_zero;
      exp_add_eq "c77=0" "&(bitval carry_s77)" cmr_zero;
OCAML

replace_once("dryrun_insert_after_entry",
  "      cmr_dbg_dump_full \"ENTRY\" rows_plus target_form residual_entry bad_entry\n" .
  "        free_atoms forced tbl atoms extra_facts;\n",
  "      cmr_dbg_dump_full \"ENTRY\" rows_plus target_form residual_entry bad_entry\n" .
  "        free_atoms forced tbl atoms extra_facts;\n" . $dry_block);

replace_once("qerr_use_exp",
  "          cmr_q_try_quotient_error pnum pterm dividend w_num\n" .
  "            d_int_tm d_eq_int_th w_int_tm w_eq_int_th d_form w_form\n" .
  "            rows_plus extra_facts tbl atoms free_atoms forced w\n",
  "          cmr_q_try_quotient_error pnum pterm dividend w_num\n" .
  "            d_int_tm d_eq_int_th w_int_tm w_eq_int_th d_form w_form\n" .
  "            !exp_rows !exp_extra !exp_tbl atoms free_atoms forced w\n");

replace_once("extra_candidates",
  "  let candidates = cmr_q_quotient_candidates pnum rows in\n" .
  "  cmr_dbg_line (\"DBG_QERR_CAND_COUNT | \" ^ string_of_int (List.length candidates) ^ \"\\n\");\n",
  "  let candidates = cmr_q_quotient_candidates pnum rows in\n" .
  "  let qflat s =\n" .
  "    let b = Buffer.create (String.length s) in\n" .
  "    let last_space = ref false in\n" .
  "    String.iter (fun c ->\n" .
  "        let c' = if c = '\\n' || c = '\\t' then ' ' else c in\n" .
  "        if c' = ' ' then begin\n" .
  "          if not !last_space then Buffer.add_char b ' '; last_space := true\n" .
  "        end else begin Buffer.add_char b c'; last_space := false end) s;\n" .
  "    Buffer.contents b in\n" .
  "  let qhas s sub =\n" .
  "    let n = String.length s and m = String.length sub in\n" .
  "    let rec go i = i + m <= n && (String.sub s i m = sub || go (i+1)) in\n" .
  "    go 0 in\n" .
  "  let qextras = ref [] in\n" .
  "  List.iter (fun a ->\n" .
  "      let s = qflat (string_of_term a) in\n" .
  "      if qhas s \"&(val mulhi_s27)\" then\n" .
  "        qextras := !qextras @ [(a, 1, ([(a, cmr_one)], cmr_one));\n" .
  "                               (a, 0, ([(a, cmr_one)], cmr_zero))];\n" .
  "      if qhas s \"word_subword\" && qhas s \"sum_s45\" &&\n" .
  "         qhas s \"sum_s44\" && qhas s \"9,64\" then\n" .
  "        qextras := !qextras @ [(a, 1, ([(a, cmr_one)], cmr_one));\n" .
  "                               (a, 0, ([(a, cmr_one)], cmr_zero))]\n" .
  "    ) atoms_all;\n" .
  "  let candidates = candidates @ !qextras in\n" .
  "  List.iter (fun (q_atom, sgn, q_form) ->\n" .
  "      cmr_dbg_line (\"DBG_QERR_EXTRA_CAND | \" ^ cmr_short q_atom ^\n" .
  "        \" | sign=\" ^ string_of_int sgn ^\n" .
  "        \" | form=\" ^ cmr_dbg_lf_string q_form ^ \"\\n\")) !qextras;\n" .
  "  cmr_dbg_line (\"DBG_QERR_CAND_COUNT | \" ^ string_of_int (List.length candidates) ^ \"\\n\");\n");

open my $ofh, '>', $outfile or die $!;
print $ofh $src; close $ofh;
print "dryrun instrumented $infile -> $outfile bytes=" . length($src) . "\n";
