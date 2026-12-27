use strict; use warnings; use Math::BigInt;
our $p = Math::BigInt->new(2)->bpow(256) - Math::BigInt->new(2)->bpow(224) + Math::BigInt->new(2)->bpow(192) + Math::BigInt->new(2)->bpow(96) - 1;
our $B = Math::BigInt->new(2)->bpow(64);
sub BI { Math::BigInt->new($_[0]) }
sub modp { my $x = $_[0]->copy; $x->bmod($p); $x->badd($p) if $x->is_neg; return $x; }
sub invp { my $a = modp($_[0]); my ($r0,$r1)=($p->copy,$a->copy); my ($s0,$s1)=(BI(0),BI(1));
  while (!$r1->is_zero) { my $q=$r0->copy->bdiv($r1); my $r2=$r0->copy->bsub($q->copy->bmul($r1)); my $s2=$s0->copy->bsub($q->copy->bmul($s1)); ($r0,$r1,$s0,$s1)=($r1,$r2,$s1,$s2); }
  return modp($s0); }
our (@rows, @res, $rc);
sub load_dump {
  open my $fh, '<', 'dbg_lines.txt' or die $!;
  my @lines = <$fh>; close $fh;
  my $start = 0;
  for my $i (0..$#lines) { $start = $i if $lines[$i] =~ /^DBG_REFUSAL count=8/; }
  my $cur;
  for my $i ($start..$#lines) {
    my $l=$lines[$i];
    if ($l =~ /^DBG_ROW_TH \|/) { push @rows,$cur if $cur; $cur={atoms=>[],const=>BI(0)}; next; }
    if ($l =~ /^DBG_ROW_ATOM \| (.*) \| (-?[0-9]+)$/) { push @{$cur->{atoms}}, [$1, BI($2)]; next; }
    if ($l =~ /^DBG_ROW_CONST \| (-?[0-9]+)$/) { $cur->{const}=BI($1); next; }
    if ($l =~ /^DBG_RESIDUAL_ATOM \| (.*) \| (-?[0-9]+)$/) { push @res, [$1, BI($2)]; next; }
    if ($l =~ /^DBG_RESIDUAL_CONST \| (-?[0-9]+)$/) { push @res, ['__CONST__', BI($1)]; next; }
    if ($l =~ /^DBG_BAD/) { push @rows,$cur if $cur; $cur=undef; last; }
  }
}
sub build_basis {
  my (@extra)=@_;
  my @R = (@rows, @extra);
  my @atoms; my %idx;
  my $intern = sub { my $a=$_[0]; if (!exists $idx{$a}) { $idx{$a}=scalar(@atoms); push @atoms,$a; } return $idx{$a}; };
  for my $r (@R) { $intern->($_->[0]) for @{$r->{atoms}}; }
  for my $r (@res) { $intern->($r->[0]) if $r->[0] ne '__CONST__'; }
  my $n = scalar(@atoms);
  my $vec_of = sub { my ($r)=@_; my @v = map { BI(0) } (0..$n);
    for my $t (@{$r->{atoms}}) { my $i=$intern->($t->[0]); $v[$i]=modp($v[$i]->copy->badd($t->[1])); }
    $v[$n]=modp($r->{const}); return \@v; };
  my @basis;
  for my $r (@R) {
    my @w = map { modp($_) } @{$vec_of->($r)};
    for my $b (@basis) { my $piv=$b->[0]; my $c=$w[$piv]; next if $c->is_zero;
      my $f=modp($c->copy->bmul(invp($b->[1]->[$piv])));
      for my $j (0..$n) { $w[$j]=modp($w[$j]->copy->bsub($f->copy->bmul($b->[1]->[$j]))); }
    }
    my $piv=-1; for my $j (0..$n) { if (!$w[$j]->is_zero) { $piv=$j; last; } }
    push @basis, [$piv, \@w] if $piv>=0;
  }
  return ($n, $intern, \@basis, \@atoms);
}
sub in_span {
  my ($label, $formpair, $n, $intern, $basis, $atoms) = @_;
  my @v = map { BI(0) } (0..$n);
  for my $t (@{$formpair->{atoms}}) { my $i=$intern->($t->[0]); $v[$i]=modp($v[$i]->copy->badd($t->[1])); }
  $v[$n]=modp($formpair->{const});
  for my $b (@$basis) { my $piv=$b->[0]; my $c=$v[$piv]; next if $c->is_zero;
    my $f=modp($c->copy->bmul(invp($b->[1]->[$piv])));
    for my $j (0..$n) { $v[$j]=modp($v[$j]->copy->bsub($f->copy->bmul($b->[1]->[$j]))); }
  }
  my @nz = grep { !$v[$_]->is_zero } (0..$n);
  print "$label: ", (@nz ? "NO" : "YES"), (@nz ? " nz=".join(",", map { $_==$n ? "CONST" : $atoms->[$_] } @nz) : ""), "\n";
}
sub mkform { my (@terms)=@_; my $const=BI(0); my @at;
  for my $t (@terms) { if ($t->[0] eq 'CONST') { $const=$t->[1]->copy; } else { push @at, [$t->[0], ref($t->[1]) ? $t->[1]->copy : BI($t->[1])]; } }
  return {atoms=>\@at, const=>$const}; }
1;
