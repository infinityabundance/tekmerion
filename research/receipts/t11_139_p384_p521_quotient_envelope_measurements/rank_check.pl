#!/usr/bin/perl
use strict; use warnings; use Math::BigInt;
my $dir = 'research/receipts/t11_139_p384_p521_quotient_envelope_measurements';
sub rd { open my $f,'<',$_[0] or die "open $_[0]: $!"; my @o; while(<$f>){chomp; push @o,[split /\t/,$_,-1];} close $f; \@o }
sub sl { open my $f,'<',$_[0] or die; local $/; my $s=<$f>; close $f; chomp $s; $s }
my $prefix = "$dir/$ARGV[0]";
my @meta = @{rd("${prefix}_rowmeta.tsv")};
my %R;
for my $m (@meta) { $R{$m->[0]} = {idx=>$m->[0], const=>$m->[1], atoms=>[]}; }
for my $t (@{rd("${prefix}_rows.tsv")}) { push @{$R{$t->[0]}->{atoms}}, [$t->[1], $t->[2]]; }
my @rows = map { $R{$_} } sort { $a <=> $b } keys %R;
my (@atoms, %idx);
for my $r (@rows) { for my $t (@{$r->{atoms}}) { if(!exists $idx{$t->[0]}){ $idx{$t->[0]}=scalar(@atoms); push @atoms,$t->[0]; } } }
my $n = scalar(@atoms); my $N = $n+1;
print "natoms=$n rows=" . scalar(@rows) . "\n";
my $mod = Math::BigInt->new($ARGV[1] || "1000003");
my $mstr = $mod->bstr;
my @mat;
for my $r (@rows) {
  my @v = map { Math::BigInt->new(0) } (0..$n);
  for my $t (@{$r->{atoms}}) {
    my $i = $idx{$t->[0]};
    my $c = Math::BigInt->new($t->[1]); $c->bmod($mod); $c->badd($mod) if $c->is_neg;
    $v[$i]->badd($c); $v[$i]->bmod($mod);
  }
  my $c = Math::BigInt->new($r->{const}); $c->bmod($mod); $c->badd($mod) if $c->is_neg;
  $v[$n]->badd($c); $v[$n]->bmod($mod);
  push @mat, \@v;
}
# Gaussian elimination with pivot column only atoms (for skip-free) and with constant optional
sub invmod {
  my ($a0) = @_;
  my $a = $a0->copy->bmod($mod); $a->badd($mod) if $a->is_neg;
  my ($t,$nt)=(Math::BigInt->new(0),Math::BigInt->new(1));
  my ($r,$nr)=($mod->copy,$a->copy);
  while(!$nr->is_zero){
    my $q=$r->copy->bdiv($nr);
    my $t2=$t->copy->bsub($q->copy->bmul($nt));
    my $r2=$r->copy->bsub($q->copy->bmul($nr));
    ($t,$nt)=($nt,$t2); ($r,$nr)=($nr,$r2);
  }
  $t->bmod($mod); $t->badd($mod) if $t->is_neg; $t;
}
sub rank_of {
  my ($cols_lo,$cols_hi,$mat_in) = @_;
  my @M = map { [map { $_->copy } @$_] } @$mat_in;
  my @pivs;
  my $row=0;
  for my $col ($cols_lo..$cols_hi) {
    my $sel=-1;
    for my $i ($row..$#M) { if(!$M[$i][$col]->is_zero){$sel=$i;last;} }
    next if $sel<0;
    @M[$row,$sel]=@M[$sel,$row];
    my $inv=invmod($M[$row][$col]);
    for my $j ($col..$N-1) { $M[$row][$j]=$M[$row][$j]->copy->bmul($inv)->bmod($mod); }
    for my $i (0..$#M) {
      next if $i==$row;
      my $c=$M[$i][$col]; next if $c->is_zero;
      for my $j ($col..$N-1) {
        my $z=$c->copy->bmul($M[$row][$j])->bmod($mod);
        $M[$i][$j]=$M[$i][$j]->copy->bsub($z)->bmod($mod);
        $M[$i][$j]->badd($mod) if $M[$i][$j]->is_neg;
      }
    }
    push @pivs,$col; $row++;
    last if $row >= scalar(@M);
  }
  return (scalar(@pivs), \@pivs);
}
my ($r1,$p1)=rank_of(0,$n-1,\@mat);
my ($r2,$p2)=rank_of(0,$n,\@mat);
print "rank_atoms_only=$r1\nrank_with_const=$r2\n";
print "pivots_with_const=", join(",", map { $_==$n?'CONST':$_ } @$p2), "\n";
