#!/usr/bin/perl
# Exact residual reduction and coefficient-relation analysis (Math::BigInt).
use strict; use warnings; use Math::BigInt;
sub BI { Math::BigInt->new($_[0]) }
sub p2 { BI(2)->bpow($_[0]) }
my $p256 = p2(256) - p2(224) + p2(192) + p2(96) - 1;
my $p384 = p2(384) - p2(128) - p2(96) + p2(32) - 1;
my $p521 = p2(521) - 1;
my %P = (p256 => $p256, p384 => $p384, p521 => $p521, p256_alt => $p256);

my $dir = $ARGV[0] || '.';
sub load_lin {
  my ($file) = @_;
  open my $fh, '<', $file or die "open $file: $!";
  my @out;
  while (<$fh>) { chomp; my @f = split /\t/; push @out, \@f; }
  close $fh; return \@out;
}
sub load_rows {
  my ($prefix) = @_;
  my @meta = @{load_lin("${prefix}_rowmeta.tsv")};
  my %rows; my @order;
  for my $m (@meta) {
    my ($idx,$c,$th) = @$m;
    push @order, $idx;
    $rows{$idx} = {idx=>$idx, const=>$c, th=>$th, atoms=>[]};
  }
  for my $t (@{load_lin("${prefix}_rows.tsv")}) {
    my ($idx,$atom,$coeff) = @$t;
    push @{$rows{$idx}->{atoms}}, [$atom,$coeff];
  }
  return [ map { $rows{$_} } @order ];
}
sub slurp { open my $fh, '<', $_[0] or die $!; local $/; my $s=<$fh>; close $fh; chomp $s; return $s; }
sub modpos { my ($x,$p)=@_; my $m=$x->copy->bmod($p); $m->badd($p) if $m->is_neg; return $m; }

for my $name (qw(p384_alt p521_alt)) {
  my $mod = $name =~ /^p384/ ? $p384 : $p521;
  my $res = load_lin("$dir/${name}_residual.tsv");
  my $rc = BI(slurp("$dir/${name}_residual_const.txt"));
  my $bad = load_lin("$dir/${name}_bad.tsv");
  my %badset = map { $_->[0] => 1 } @$bad;
  print "=== $name modulus=$mod ===\n";
  print "p digits=", length($mod->bstr), " residual_const=$rc\n";
  my $q = $rc->copy->bdiv($mod);
  my $rem = $rc->copy->bsub($q->copy->bmul($mod));
  my $rempos = modpos($rc,$mod);
  print "const_div_p=$q const_mod_p=$rempos\n";
  my $cand = $res->[0][0]; # dummy
  my $sum_red = $rempos->copy;
  print "reduced form:\n";
  my @reduced;
  for my $t (@$res) {
    my ($atom,$coeff) = @$t;
    my $c = BI($coeff);
    my $m = modpos($c,$mod);
    # express coeff relative to p, powers of 2, and delta
    print "  $atom\n    coeff=$coeff\n    coeff_mod_p=$m\n";
    push @reduced, [$atom, $m, $c];
  }
  print "  CONST=$rempos\n";
  # Solve reduced form = 0 mod p for small atom values? Check p384 bits.
  if ($name eq 'p384_alt') {
    my $delta = p2(384)->bsub($p384);
    print "delta=2^384-p=$delta\n";
    for my $c63 (0,1) { for my $c30 (0,1) { for my $c51 (0,1) { for my $c45 (0,1) {
      my $val = $delta->copy->bneg->bmul($c63);
      $val->badd(p2(64)->bmul($c51));
      $val->badd(p2(64)->bmul($c45));
      $val->badd(p2(64)->bmul($delta)->bmul($c30));
      $val->bsub(p2(64));
      my $ok = ($val->copy->bmod($p384)->is_zero) ? "YES" : "no";
      print "  bitassign c63=$c63 c30=$c30 c51=$c51 c45=$c45 reduced_value=$val -> $ok\n" if $ok eq "YES" || ($c63==0 && $c30==0);
    }}}}
  }
  if ($name eq 'p521_alt') {
    my $two64 = p2(64); my $two55 = p2(55);
    my $cm = modpos($rc,$p521);
    print "c_mod_p - (p - (2^55-1)) = ", $cm->copy->bsub($p521->copy->bsub($two55->copy->bsub(1)))->bstr, "\n";
    my $val0 = $cm->copy; # c mod p
    # reduced: -c60 + 2^64 u45 + u77 + 2^55 c77 + c_mod
    for my $c60 (0,1) { for my $c77 (0,1) {
      # solve 2^64 u45 + u77 = c60 - c_mod - 2^55 c77 as integer (since |LHS| small, congruence must be exact?)
      my $rhs = BI($c60)->bsub($cm)->bsub($two55->copy->bmul($c77));
      my $q64 = $rhs->copy->bdiv($two64);
      my $r64 = $rhs->copy->bsub($q64->copy->bmul($two64));
      print "  bits c60=$c60 c77=$c77 rhs=$rhs q64=$q64 r64=$r64\n";
      if (!$q64->is_neg && $r64->bcmp($two55) < 0 && !$r64->is_neg) {
        my $test = $two64->copy->bmul($q64)->badd($r64)->badd($two55->copy->bmul($c77))->bsub($c60)->badd($cm);
        print "    candidate u45=$q64 u77=$r64 test_mod_p=", $test->copy->bmod($p521), "\n";
      }
    }}
    # Also print c as power-of-two expression check: c = -(2^55-1)*2^521?
    my $alt = p2(521)->bsub(p2(576));
    print "c == 2^521 - 2^576 ? ", ($rc->copy->bcmp($alt)==0 ? "YES":"no"), "\n";
    print "c == -(2^55-1)*2^521 ? ", (BI($rc)->bcmp(p2(55)->bsub(1)->bmul(p2(521))->bneg)==0 ? "YES":"no"), "\n";
  }
}
# p384 coefficient identities printed explicitly
print "=== p384 identities ===\n";
my $delta = p2(384)->bsub($p384);
print "2^384 - p384 = $delta\n";
print "p384 + 2^64 = ", ($p384->copy->badd(p2(64)))->bstr, "\n";
print "2^64*(2^384-p384) = ", ($delta->copy->bmul(p2(64)))->bstr, "\n";
print "2^192+2^160-2^96+2^64 = ", (p2(192)->badd(p2(160))->bsub(p2(96))->badd(p2(64)))->bstr, "\n";
