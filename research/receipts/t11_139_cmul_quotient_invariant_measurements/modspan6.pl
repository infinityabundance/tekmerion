use strict; use warnings; use Math::BigInt; require './spanlib.pl';
load_dump(); our @rows; our @res;
my $B=$main::B; my $B2=$B->copy->bmul($B); my $B3=$B2->copy->bmul($B); my $B4=$B3->copy->bmul($B);
sub lrow { my (@t)=@_; my @a; my $c=BI(0);
 for my $x (@t) { if ($x->[0] eq 'CONST') { $c= ref($x->[1])?$x->[1]->copy:BI($x->[1]); } else { push @a,[$x->[0], ref($x->[1])?$x->[1]->copy:BI($x->[1])]; } }
 return {atoms=>\@a, const=>$c}; }
my $V=sub{"&(val $_[0])"};
# word_op rows:
# a0 = 2^32*(sum_s10 - 2^32*mulhi_s16) + H9
my $r_a0 = lrow([$V->("word_subword_join_s10_s9"),1],[$V->("sum_s10"),-$B->copy->bdiv(1)], # placeholder
);
# build with exact coefficients
my $K32 = Math::BigInt->new(2)->bpow(32);
my $a0atom = '&(val (word_subword (word_join sum_s10 sum_s9) (32,64)))';
my $r_sub = lrow([$a0atom,1],[$V->("sum_s10"),$K32->copy->bneg],[$V->("mulhi_s16"),$K32->copy->bmul($K32)],[$V->("H9"),-1]);
# sum_s9 = 2^32 H9 + L9
my $r_s9 = lrow([$V->("sum_s9"),1],[$V->("H9"),$K32->copy->bneg],[$V->("L9"),-1]);
# sum_s29 = 2^32 H29 + mask
my $mask='&(val (word_and (word 4294967295) sum_s29))';
my $r_s29 = lrow([$V->("sum_s29"),1],[$V->("H29"),$K32->copy->bneg],[$mask,-1]);
# maybe mulhi_s16 relation already row20; low32 via h - 32*M; good.
my $mkres = sub { my @at = grep { $_->[0] ne '__CONST__' } @res; my ($c) = map { $_->[1] } grep { $_->[0] eq '__CONST__' } @res; return {atoms=>\@at, const=>$c}; };
sub testx { my ($label,@extra)=@_; my ($n2,$i2,$b2,$a2)=build_basis(@extra); in_span($label, $mkres->(), $n2,$i2,$b2,$a2); }
testx("base");
testx("+wordops", $r_sub,$r_s9,$r_s29);
# also add shift facts? not equalities; ignore modular span
