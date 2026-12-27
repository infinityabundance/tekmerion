use strict; use warnings;
# Corroboration for the instrumentation unit test when cargo cannot rebuild
# under the host memory cap: every old anchor in cmul_mem_stage_patches() (plus
# the final-tactic anchors) must occur exactly once in the emitted tactic.
my $root = '/mnt/1tb_kingston/Tekmerion';
open my $fh, '<', "$root/src/tools/tomont_memory_diagnosis.rs" or die $!;
local $/; my $src = <$fh>; close $fh;
my ($fn) = $src =~ /(pub fn cmul_mem_stage_patches\(\).*?\n\}\n)/s or die "patch fn not found";
my @raw = $fn =~ /r#"(.*?)"#/sg;
die "odd raw string count " . scalar(@raw) if @raw % 2;
open my $tf, '<', "$root/research/receipts/t11_139_cmul_quotient_invariant_measurements/cmul_p256_emitted_new.tactic" or die $!;
local $/; my $tactic = <$tf>; close $tf;
my ($ok, $bad) = (0, 0);
for (my $i = 0; $i < @raw; $i += 2) {
  my ($old, $new) = ($raw[$i], $raw[$i+1]);
  my $name = ($new =~ /tek_mem_sampled[^"]*"([^"]+)"/) ? $1 : "patch$i";
  my $count = () = $tactic =~ /\Q$old\E/g;
  if ($count == 1) { $ok++; } else { $bad++; print "ANCHOR_FAIL index=$i count=$count\n"; }
}
for my $pair (
  ['X86_ACCSTEPS_TAC ', 1],
  ["\nBRIDGE_CMUL_TAC ", 1],
  ['ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[] THEN STRIP_TAC THEN', 1],
  ['CONV_TAC SYM_CONV THEN CONV_TAC(RAND_CONV BIGNUM_LEXPAND_CONV) THEN', 1],
  ["ASM_REWRITE_TAC[] THEN\nRULE_ASSUM_TAC(REWRITE_RULE [REAL_BITVAL_NOT; ADD_CLAUSES; VAL_WORD_BITVAL]) THEN\n", 1],
  ["THEN\nDISCARD_STATE_TAC ", 1],
  ['try' . "\n    (", 1],
) {
  my ($needle, $want) = @$pair;
  my $count = () = $tactic =~ /\Q$needle\E/g;
  if ($count == $want) { $ok++; } else { $bad++; print "FINAL_ANCHOR_FAIL count=$count want=$want\n"; }
}
print "anchors_patch_pairs=", scalar(@raw)/2, " checks_ok=$ok checks_bad=$bad\n";
exit($bad ? 1 : 0);
