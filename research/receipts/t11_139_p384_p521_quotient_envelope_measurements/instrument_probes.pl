#!/usr/bin/perl
# Measurement-only: add bounded certificate probes at the residual refusal point
# of an already-instrumented scratch tactic. Never touches repository sources.
use strict; use warnings;
my ($infile, $outfile) = @ARGV;
die "usage: instrument_probes.pl <in.tactic> <out.tactic>\n" unless $infile && $outfile;
open my $ifh, '<', $infile or die $!;
local $/; my $src = <$ifh>; close $ifh;

my $anchor = "            cmr_dbg_dump_full \"REFUSAL\" !rows_acc target_form residual bad\n";
my $pos = index($src, $anchor);
die "refusal anchor missing\n" if $pos < 0;
my $pos2 = index($src, $anchor, $pos + length($anchor));
die "refusal anchor not unique\n" if $pos2 >= 0;

my $probe = <<'OCAML';
            (let flatten s =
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
             let has_sub s sub =
               let n = String.length s and m = String.length sub in
               let rec go i = i + m <= n && (String.sub s i m = sub || go (i+1)) in
               go 0 in
             let find_atom sub =
               List.find_opt (fun a -> has_sub (flatten (string_of_term a)) sub) atoms in
             let probe label goal =
               try
                 ignore(cmr_q_prove_all ("probe_" ^ label) !rows_acc extra_facts
                          tbl_acc goal);
                 cmr_dbg_line ("PROBE | " ^ label ^ " | OK\n")
               with Failure s ->
                 cmr_dbg_line ("PROBE | " ^ label ^ " | FAIL | " ^
                   cmr_dbg_trunc s ^ "\n") in
             let probe_eq label atom sub v =
               match find_atom sub with
               | None -> cmr_dbg_line ("PROBE_SKIP | " ^ label ^ " | no atom\n")
               | Some a -> probe label (mk_eq(a, bridge_int_lit v)) in
             let probe_le label atom sub v =
               match find_atom sub with
               | None -> cmr_dbg_line ("PROBE_SKIP | " ^ label ^ " | no atom\n")
               | Some a -> probe label (BRIDGE_INT_LE a (bridge_int_lit v)) in
             let probe_sum_eq label a1 s1 a2 s2 v =
               match find_atom s1, find_atom s2 with
               | Some x, Some y ->
                   let sum = mk_binop bridge_int_add_tm x y in
                   probe label (mk_eq(sum, bridge_int_lit v))
               | _ -> cmr_dbg_line ("PROBE_SKIP | " ^ label ^ " | no atom\n") in
             let probe_q label qform =
               let q_int_tm = bridge_lf_term qform in
               let r_form = bridge_lf_add d_form (bridge_lf_neg (bridge_lf_scale pnum qform)) in
               let r_tm = bridge_lf_term r_form in
               probe (label ^ "_r_ge") (BRIDGE_INT_LE (bridge_int_lit (Num.minus_num pnum)) r_tm);
               probe (label ^ "_r_lt") (mk_binop `(<):int->int->bool` r_tm (bridge_int_lit pnum)) in
             let qof a c = ([(a, cmr_one)], c) in
             let p384_bits = ["&(bitval carry_s63)"; "&(bitval carry_s30)";
                              "&(bitval carry_s29)"; "&(bitval carry_s51)";
                              "&(bitval carry_s45)"] in
             List.iter (fun s ->
                 let nm = s in
                 ignore(probe_eq (nm ^ "=0") None s cmr_zero);
                 ignore(probe_eq (nm ^ "=1") None s cmr_one)) p384_bits;
             ignore(probe_sum_eq "c51+c45=1" None "&(bitval carry_s51)" None "&(bitval carry_s45)" cmr_one);
             (match find_atom "&(val sum_s30)", find_atom "&(val mulhi_s27)" with
              | Some s30, Some mh ->
                  probe_q "q_sum_s30" (qof s30 cmr_zero);
                  probe_q "q_mulhi_plus1" (qof mh cmr_one);
                  probe_q "q_mulhi" (qof mh cmr_zero)
              | _ -> ());
             let p521_checks = [
               ("Eq", "u45=0", "&(val (word_ushr sum_s45 9))", "0");
               ("Le", "sum_s45<=511", "&(val sum_s45)", "511");
               ("Le", "mulhi_s42<=510", "&(val mulhi_s42)", "510");
               ("Le", "mulhi_s42<=511", "&(val mulhi_s42)", "511");
               ("Eq", "c60=0", "&(bitval carry_s60)", "0");
               ("Eq", "c60=1", "&(bitval carry_s60)", "1");
               ("Eq", "c77=0", "&(bitval carry_s77)", "0");
               ("Eq", "c77=1", "&(bitval carry_s77)", "1");
               ("Eq", "u77=max", "&(val (word_ushr sum_s77 9))", "36028797018963967");
               ("Eq", "u77=0", "&(val (word_ushr sum_s77 9))", "0");
             ] in
             List.iter (fun (kind, label, sub, vs) ->
                 let v = Num.num_of_int (int_of_string vs) in
                 match find_atom sub with
                 | None -> cmr_dbg_line ("PROBE_SKIP | " ^ label ^ " | no atom\n")
                 | Some a ->
                     let goal = if kind = "Eq" then mk_eq(a, bridge_int_lit v)
                                else BRIDGE_INT_LE a (bridge_int_lit v) in
                     probe label goal) p521_checks;
             (match find_atom "word_subword" with
              | Some _ ->
                  let cand = List.filter (fun a ->
                      let s = flatten (string_of_term a) in
                      has_sub s "word_subword" && has_sub s "sum_s45" &&
                      has_sub s "sum_s44" && has_sub s "9,64") atoms in
                  (match cand with
                   | h :: _ ->
                       probe_q "q_h_join" (qof h cmr_zero);
                       probe_q "q_h_join_plus1" (qof h cmr_one)
                   | [] -> ())
              | None -> ());
             ()) ;
OCAML

substr($src, $pos, 0) = $probe;
open my $ofh, '>', $outfile or die $!;
print $ofh $src; close $ofh;
print "probes instrumented $infile -> $outfile bytes=" . length($src) . "\n";
