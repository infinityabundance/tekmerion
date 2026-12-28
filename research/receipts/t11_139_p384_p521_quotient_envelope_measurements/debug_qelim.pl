#!/usr/bin/perl
use strict; use warnings; use Math::BigInt;
use lib '.';
require './research/receipts/t11_139_p384_p521_quotient_envelope_measurements/qelim.pl';
sub BI { Math::BigInt->new($_[0]) }
my $dir = 'research/receipts/t11_139_p384_p521_quotient_envelope_measurements';
sub rd { open my $f,'<',$_[0] or die; my @o; while(<$f>){chomp; push @o,[split /\t/,$_,-1];} close $f; \@o }
sub sl { open my $f,'<',$_[0] or die; local $/; my $s=<$f>; close $f; chomp $s; $s }
my $prefix = "$dir/p384_alt";
my @meta = @{rd("${prefix}_rowmeta.tsv")};
my %R;
for my $m (@meta) { $R{$m->[0]} = {idx=>$m->[0], const=>$m->[1], atoms=>[]}; }
for my $t (@{rd("${prefix}_rows.tsv")}) { push @{$R{$t->[0]}->{atoms}}, [$t->[1], $t->[2]]; }
my @rows = map { $R{$_} } sort { $a <=> $b } keys %R;
my @res = @{rd("${prefix}_residual.tsv")};
my $resc = sl("${prefix}_residual_const.txt");
my @tgt = @{rd("${prefix}_target.tsv")};
my $tgtc = sl("${prefix}_target_const.txt");
my (@atoms, %idx);
my $intern = sub { my $a=shift; if(!exists $idx{$a}){ $idx{$a}=scalar(@atoms); push @atoms,$a; } };
$intern->($_->[0]) for map { @{$_->{atoms}} } @rows;
$intern->($_->[0]) for @res, @tgt;
my $n = scalar(@atoms);
my @fn = map { $_->[0] } @{rd("${prefix}_free.tsv")};
my $basis = qelim::build_basis(\@rows, \%idx, $n, \@fn);
print "natoms=$n rows=" . scalar(@rows) . " basis_rank=" . scalar(@$basis) . "\n";
print "pivots=", join(",", map { $_->[2] } @$basis), "\n";
for my $j (0..$n-1) { print "atom $j = $atoms[$j]\n" if grep { $_->[2]==$j } @$basis; }
my $bad=0;
for my $r (@rows) {
  my ($v,$d) = qelim::reduce_form($basis, $r, \%idx, $n);
  my @nz = grep { !$v->[$_]->is_zero } (0..$n);
  if (@nz) {
    print "ROW $r->{idx} NOT_REDUCED nz=" . scalar(@nz) . " den=$d\n";
    for my $j (@nz) { print "   ", ($j==$n ? 'CONST' : $atoms[$j]), " = ", $v->[$j]->bstr, "\n"; }
    $bad++;
  }
}
print "rows_not_reduced_by_own_basis=$bad\n";
# full basis rank without skip
my $b2 = qelim::build_basis(\@rows, \%idx, $n, []);
print "basis_rank_skip_free=0: " . scalar(@$b2) . "\n";
# check pivot values
my $bp = 0;
for my $b (@$basis) { my ($bv,$bd,$piv)=@$b; if ($bv->[$piv]->bcmp($bd)!=0) { $bp++; } }
print "basis_rows_with_pivot_not_1=$bp\n";
