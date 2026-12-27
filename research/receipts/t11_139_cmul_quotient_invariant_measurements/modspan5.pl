use strict; use warnings; use Math::BigInt; require './spanlib.pl';
load_dump(); our @rows; our @res;
my ($n,$intern,$basis,$atoms) = build_basis();
# build for each branch set, recompute basis
my $B=$main::B; my $Bm1=$B->copy->bsub(1); my $m32=Math::BigInt->new(2)->bpow(32)->bsub(1);
sub eqrow { my ($a,$v)=@_; return {atoms=>[[$a, BI(1)]], const=>BI(0)->bsub($v)}; }
sub mkresform { my @at = grep { $_->[0] ne '__CONST__' } @res; my ($c) = map { $_->[1] } grep { $_->[0] eq '__CONST__' } @res; return {atoms=>\@at, const=>$c}; }
sub testx { my ($label,@extra)=@_;
  my ($n2,$i2,$b2,$a2)=build_basis(@extra);
  in_span($label, mkresform(), $n2,$i2,$b2,$a2);
}
my $s29='&(val sum_s29)'; my $mask='&(val (word_and (word 4294967295) sum_s29))';
my $c29='&(bitval carry_s29)'; my $c33='&(bitval carry_s33)'; my $c40='&(bitval carry_s40)';
testx("sign0 full", eqrow($s29,0), eqrow($mask,0), eqrow($c29,0), eqrow($c33,0), eqrow($c40,0));
testx("sign1 full", eqrow($s29,$Bm1), eqrow($mask,$m32), eqrow($c29,1), eqrow($c33,1), eqrow($c40,1));
testx("sign0 +c29", eqrow($s29,0), eqrow($mask,0), eqrow($c29,0));
testx("sign1 +c29", eqrow($s29,$Bm1), eqrow($mask,$m32), eqrow($c29,1));
testx("c29=0 only", eqrow($c29,0));
testx("c29=1 only", eqrow($c29,1));
