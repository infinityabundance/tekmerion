#!/usr/bin/perl
# Exact arithmetic verification of the orchestrator coefficient claims and
# derived relations, using Math::BigInt only (no floating point, no Python).
use strict; use warnings; use Math::BigInt;
sub BI { Math::BigInt->new($_[0]) }
sub p2 { BI(2)->bpow($_[0]) }

my $p256 = p2(256) - p2(224) + p2(192) + p2(96) - 1;
my $p384 = p2(384) - p2(128) - p2(96) + p2(32) - 1;
my $p521 = p2(521) - 1;
my %P = (p256 => $p256, p384 => $p384, p521 => $p521);
for my $k (qw(p256 p384 p521)) {
  print "P_$k = ", $P{$k}->bsstr, "\n";
}

sub load_bad {
  my ($file) = @_;
  open my $fh, '<', $file or die "open $file: $!";
  my @out;
  while (<$fh>) { chomp; my @f = split /\t/; push @out, \@f; }
  close $fh; return \@out;
}
sub load_lin {
  my ($file) = @_;
  open my $fh, '<', $file or die "open $file: $!";
  my @out;
  while (<$fh>) { chomp; my @f = split /\t/; push @out, \@f; }
  close $fh; return \@out;
}
sub slurp { open my $fh, '<', $_[0] or die $!; local $/; my $s=<$fh>; close $fh; chomp $s; return $s; }

my $dir = $ARGV[0] || '.';
my $f1 = slurp("$dir/p384_alt_residual_const.txt");
my $f2 = slurp("$dir/p521_alt_residual_const.txt");
print "p384_residual_const = $f1\n";
print "p521_residual_const = $f2\n";

print "\n=== p384 residual terms mod p384 and relations ===\n";
my $r384 = load_lin("$dir/p384_alt_residual.tsv");
for my $t (@$r384) {
  my ($atom, $coeff) = @$t;
  my $c = BI($coeff);
  my $m = $c->copy->bmod($p384);
  my $mpos = $m->copy->badd($p384)->bmod($p384);
  my $q = $c->copy->bsub($m)->bdiv($p384);
  print "atom=$atom\n  coeff=$coeff\n  coeff_mod_p=$mpos\n  coeff_div_p_floor=$q\n";
  # express against powers of 2 and p
  for my $k (32,64,96,128,160,192,384) {
    if ($c->copy->bcmp(p2($k)) == 0) { print "  == 2^$k\n"; }
    if ($c->copy->bcmp(p2($k)->bneg) == 0) { print "  == -2^$k\n"; }
  }
  if ($c->copy->bcmp($p384) == 0) { print "  == p384\n"; }
  if ($c->copy->bcmp($p384->copy->bneg) == 0) { print "  == -p384\n"; }
}
print "check 2^384 = ", p2(384)->bsstr, "\n";
print "check 2^384 - p384 = ", (p2(384)-$p384)->bsstr, "\n";
print "p384 + 2^64 = ", ($p384 + p2(64))->bsstr, "\n";
print "2^64*(2^384 - p384) = ", (p2(64)*(p2(384)-$p384))->bsstr, "\n";
print "2^192+2^160-2^96+2^64 = ", (p2(192)+p2(160)-p2(96)+p2(64))->bsstr, "\n";

print "\n=== p521 residual terms mod p521 and relations ===\n";
my $r521 = load_lin("$dir/p521_alt_residual.tsv");
for my $t (@$r521) {
  my ($atom, $coeff) = @$t;
  my $c = BI($coeff);
  my $m = $c->copy->bmod($p521);
  my $mpos = $m->copy->badd($p521)->bmod($p521);
  my $q = $c->copy->bsub($m)->bdiv($p521);
  print "atom=$atom\n  coeff=$coeff\n  coeff_mod_p=$mpos\n  coeff_div_p_floor=$q\n";
  for my $k (64,521,576,585) {
    if ($c->copy->bcmp(p2($k)) == 0) { print "  == 2^$k\n"; }
    if ($c->copy->bcmp(p2($k)->bneg) == 0) { print "  == -2^$k\n"; }
  }
  if ($c->copy->bcmp($p521) == 0) { print "  == p521\n"; }
  if ($c->copy->bcmp($p521->copy->bneg) == 0) { print "  == -p521\n"; }
}
my $c521 = BI($f2);
print "p521 residual const mod p = ", $c521->copy->bmod($p521)->badd($p521)->bmod($p521)->bsstr, "\n";
for my $k (512,521,576) {
  if ($c521->copy->bcmp(p2($k)) == 0) { print "  const == 2^$k\n"; }
  if ($c521->copy->bcmp(p2($k)->bneg) == 0) { print "  const == -2^$k\n"; }
  for my $s (1..3) {
    my $x = $p521->copy->bmul($s)->bneg;
    if ($c521->copy->bcmp($x) == 0) { print "  const == -$s*p521\n"; }
  }
}
print "check 2^521 = ", p2(521)->bsstr, "\n";
print "check 2^521 - 1 = p521 -> ", (p2(521)-1)->bcmp($p521)==0 ? "yes":"no", "\n";
print "check 2^576 mod p521 = ", p2(576)->copy->bmod($p521)->bsstr, "\n";
print "check 2^585 = 2^64*2^521 = ", p2(585)->bsstr, "\n";
for my $t (@$r521) {
  my ($atom,$coeff)=@$t;
  if ($coeff =~ /^2473/) {
    print "compare coeff 2473... with 2^576 - p? ", (BI($coeff) - p2(576))->bsstr, "\n";
  }
}
