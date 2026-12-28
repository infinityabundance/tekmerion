#!/usr/bin/perl
# Exact mod-p row-span scenario analysis for p384_alt, p521_alt and the
# p256/p256_alt successful baselines. All arithmetic is exact Math::BigInt.
use strict; use warnings; use Math::BigInt;
use lib '.';
require './research/receipts/t11_139_p384_p521_quotient_envelope_measurements/spanlib_t38.pl';
sub BI { Math::BigInt->new($_[0]) }
sub p2 { Math::BigInt->new(2)->bpow($_[0]) }

my $p256 = p2(256) - p2(224) + p2(192) + p2(96) - 1;
my $p384 = p2(384) - p2(128) - p2(96) + p2(32) - 1;
my $p521 = p2(521) - 1;

my $dir = 'research/receipts/t11_139_p384_p521_quotient_envelope_measurements';

sub eqrow { my ($atom, $val) = @_; { atoms=>[[$atom, "1"]], const=>"-$val" }; }
sub c_row { # sum coeff_i atom_i = rhs  (coeff/rhs decimal strings)
  my ($terms, $rhs) = @_;
  return { atoms=>$terms, const=>"-$rhs" };
}
sub run {
  my ($ctx, $sys, $extras, $label) = @_;
  my $basis = spanlib_t38::add_forms($ctx, $ctx->{basis}, $extras);
  my ($yes, $rank, $nat, $nz) = spanlib_t38::in_span($ctx, $basis, $sys->{residual});
  print "SPAN | $label | " . ($yes ? "YES" : "NO") .
        " | rank=$rank natoms=$nat" .
        ($yes ? "" : " | nz=" . join(",", @$nz)) . "\n";
  return $yes;
}

my $sysname = $ARGV[0] || 'all';
for my $name (qw(p384_alt p521_alt p256 p256_alt)) {
  next if $sysname ne 'all' && $sysname ne $name;
  my $mod = $name =~ /^p384/ ? $p384 : $name =~ /^p521/ ? $p521 : $p256;
  my $sys = spanlib_t38::load_sys("$dir/$name");
  my $ctx = spanlib_t38::make_ctx($sys, $mod);
  print "=== $name natoms=$ctx->{n} rows=" . scalar(@{$sys->{rows}}) .
        " base_rank=" . scalar(@{$ctx->{basis}}) . " ===\n";
  run($ctx, $sys, [], "base_all_rows");
  if ($name eq 'p384_alt') {
    my $c63='&(bitval carry_s63)'; my $c51='&(bitval carry_s51)';
    my $c45='&(bitval carry_s45)'; my $c30='&(bitval carry_s30)';
    run($ctx, $sys, [eqrow($c63,0)], "c63=0");
    run($ctx, $sys, [eqrow($c30,0)], "c30=0");
    run($ctx, $sys, [c_row([[$c51,"1"],[$c45,"1"]], "1")], "c51+c45=1");
    run($ctx, $sys, [eqrow($c63,0), eqrow($c30,0)], "c63=0+c30=0");
    run($ctx, $sys, [eqrow($c63,0), eqrow($c30,0), c_row([[$c51,"1"],[$c45,"1"]], "1")],
        "c63=0+c30=0+c51+c45=1");
    for my $a (0..1) { for my $b (0..1) { for my $c (0..1) { for my $d (0..1) {
      run($ctx, $sys, [eqrow($c63,$a), eqrow($c30,$b), eqrow($c51,$c), eqrow($c45,$d)],
          "assign c63=$a c30=$b c51=$c c45=$d");
    }}}}
    # word-op endpoint consequences of the correction mask when carry_s45=0/1
    my $mask='&(val (word_not (word_neg (word (bitval carry_s45)))))';
    my $m1='&(val (word_and (word_not (word_neg (word (bitval carry_s45)))) (word 1)))';
    run($ctx, $sys, [eqrow($c63,0), eqrow($c30,0), eqrow($c45,1),
               eqrow($mask,"18446744073709551615"), eqrow($m1,"1")],
        "c63=0+c30=0+c45=1+mask endpoints");
    run($ctx, $sys, [eqrow($c63,0), eqrow($c30,0), eqrow($c45,0),
               eqrow($mask,"18446744073709551615"), eqrow($m1,"1")],
        "control c63=0+c30=0+c45=0+mask(ones)");
  }
  if ($name eq 'p521_alt') {
    my $c60='&(bitval carry_s60)'; my $c77='&(bitval carry_s77)';
    my $u45='&(val (word_ushr sum_s45 9))';
    my $u77='&(val (word_ushr sum_s77 9))';
    my $w55='36028797018963967';
    my $w0='0';
    run($ctx, $sys, [eqrow($u45,$w0)], "u45=0");
    run($ctx, $sys, [eqrow($u45,$w0), eqrow($c60,0), eqrow($c77,0), eqrow($u77,$w55)],
        "branch_hi c60=0 c77=0 u45=0 u77=2^55-1");
    run($ctx, $sys, [eqrow($u45,$w0), eqrow($c60,1), eqrow($c77,1), eqrow($u77,$w0)],
        "branch_lo c60=1 c77=1 u45=0 u77=0");
    run($ctx, $sys, [eqrow($u45,$w0), eqrow($c60,0), eqrow($c77,0)],
        "u45=0+both_carries0_no_u77");
    run($ctx, $sys, [eqrow($u45,$w0), eqrow($u77,$w55)], "u45=0+u77=2^55-1");
    run($ctx, $sys, [eqrow($c60,0), eqrow($c77,0), eqrow($u77,$w55)],
        "c60=0+c77=0+u77=2^55-1 (no u45)");
    run($ctx, $sys, [eqrow($u45,$w0), eqrow($c60,0), eqrow($c77,0), eqrow($u77,$w55),
               eqrow('&(val sum_s77)',"18446744073709551615")],
        "branch_hi+sum_s77=2^64-1");
    # bounds-derived split equalities
    my $sub45='&(val (word_subword sum_s45 (0,9)))';
    my $sub77='&(val (word_subword sum_s77 (0,9)))';
    run($ctx, $sys, [eqrow($u45,$w0), eqrow($sub45,"511"), eqrow($c60,0), eqrow($c77,0), eqrow($u77,$w55), eqrow($sub77,"511")],
        "branch_hi+split endpoints sub45=511 sub77=511");
    run($ctx, $sys, [eqrow($u45,$w0), eqrow($sub45,"0"), eqrow($c60,1), eqrow($c77,1), eqrow($u77,$w0), eqrow($sub77,"0")],
        "branch_lo+split endpoints sub45=0 sub77=0");
  }
  if ($name eq 'p256') {
    my $c18='&(bitval carry_s18)'; my $c29='&(bitval carry_s29)';
    my $c23='&(bitval carry_s23)'; my $c28='&(bitval carry_s28)';
    my $c33='&(bitval carry_s33)'; my $c40='&(bitval carry_s40)';
    my $mask='&(val (word_and (word 4294967295) sum_s29))';
    my $sub29='&(val (word_subword sum_s29 (0,32)))';
    my $s29='&(val sum_s29)'; my $s33='&(val sum_s33)';
    run($ctx, $sys, [eqrow($c18,0)], "quiet c18=0");
    run($ctx, $sys, [eqrow($c18,0), eqrow($c23,0), eqrow($c29,0), eqrow($mask,0), eqrow($c33,0),
               eqrow($c40,0), eqrow($sub29,0), eqrow($s29,0), eqrow($s33,0)],
        "pos_branch endpoints+c18=0");
    run($ctx, $sys, [eqrow($c18,0), eqrow($c23,0), eqrow($c29,1), eqrow($mask,4294967295),
               eqrow($c33,1), eqrow($c40,1), eqrow($sub29,4294967295),
               eqrow($s29,"18446744073709551615")],
        "neg_branch endpoints+c18=0");
    run($ctx, $sys, [eqrow($c29,0), eqrow($mask,0), eqrow($c33,0), eqrow($c40,0)],
        "pos_branch no_sub/s29/no_c18");
    run($ctx, $sys, [eqrow($c18,0), eqrow($c23,0), eqrow($c29,0), eqrow($mask,0), eqrow($c33,0), eqrow($c40,0)],
        "pos_branch +c18+c23 no_sub/s29");
  }
  if ($name eq 'p256_alt') {
    my $c28='&(bitval carry_s28)';
    my $c33='&(bitval carry_s33)'; my $c37='&(bitval carry_s37)';
    my $c41='&(bitval carry_s41)'; my $c45='&(bitval carry_s45)';
    my $c52='&(bitval carry_s52)';
    my $mask='&(val (word_and (word 4294967295) sum_s41))';
    my $sub41='&(val (word_subword sum_s41 (0,32)))';
    my $s41='&(val sum_s41)'; my $s45='&(val sum_s45)';
    run($ctx, $sys, [eqrow($c28,0)], "quiet c28=0");
    run($ctx, $sys, [eqrow($c28,0), eqrow($c33,0), eqrow($c37,0), eqrow($c41,0),
               eqrow($c45,0), eqrow($c52,0), eqrow($mask,0), eqrow($sub41,0),
               eqrow($s41,0), eqrow($s45,0)], "pos_branch endpoints+c28=0");
    run($ctx, $sys, [eqrow($c28,0), eqrow($c33,0), eqrow($c37,0), eqrow($c41,1),
               eqrow($c45,1), eqrow($c52,1), eqrow($mask,4294967295),
               eqrow($sub41,4294967295), eqrow($s41,"18446744073709551615")],
        "neg_branch endpoints+c28=0");
    run($ctx, $sys, [eqrow($c33,0), eqrow($c37,0), eqrow($c41,0),
               eqrow($c45,0), eqrow($c52,0), eqrow($mask,0), eqrow($sub41,0),
               eqrow($s41,0), eqrow($s45,0)], "pos_branch endpoints without c28");
  }
}
