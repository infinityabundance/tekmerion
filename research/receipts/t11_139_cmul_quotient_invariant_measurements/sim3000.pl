use strict; use warnings; use Math::BigInt;
# Concrete-input corroboration for the CMUL quotient-error invariant.
# This is corroboration only; the kernel proof is the authority.
# P = c*x, q = sum_s18 estimate, r = P - q*p.
# Checks: -p <= r < p, q-carries zero, top word of 5-word r is 0 or B-1
# according to sign(r), and z = r + p (if r<0) else r satisfies 0 <= z < p
# and z == P (mod p).
my $B = Math::BigInt->new(2)->bpow(64);
my $p = Math::BigInt->new(2)->bpow(256) - Math::BigInt->new(2)->bpow(224)
      + Math::BigInt->new(2)->bpow(192) + Math::BigInt->new(2)->bpow(96) - 1;
my $B4 = $B->copy->bmul($B)->bmul($B)->bmul($B);
my $B5 = $B4->copy->bmul($B);
my $K32 = Math::BigInt->new(2)->bpow(32);
my $K64 = $B->copy;
my $M32 = $K32->copy->bsub(1);
sub digits {
  my ($x, $n) = @_;
  my @d;
  for (1..$n) { push @d, $x->copy->bmod($B); $x->bdiv($B); }
  return @d;
}
my @cases;
push @cases, [Math::BigInt->new(1), Math::BigInt->new(0)];
push @cases, [$B->copy->bsub(1), $p->copy->bsub(1)];
push @cases, [$B->copy->bsub(1), Math::BigInt->new(1)];
push @cases, [Math::BigInt->new(1), $p->copy->bsub(1)];
push @cases, [$B->copy->bsub(1), Math::BigInt->new(0)];
push @cases, [Math::BigInt->new(0), Math::BigInt->new(0)];
push @cases, [Math::BigInt->new(1), $p->copy->bsub(1)];
push @cases, [$B->copy->bsub(1), $B->copy->bsub(1)];
srand(12345);
for (1..2993) {
  my $x = Math::BigInt->new(0);
  for (0..3) {
    $x->bmul($B);
    $x->badd(Math::BigInt->new(int(rand(4294967296))));
    $x->bmul(4294967296);
    $x->badd(Math::BigInt->new(int(rand(4294967296))));
  }
  $x = $x->copy->bmod($p);
  my $c = Math::BigInt->new(int(rand(4294967296)))->bmul(4294967296)
        ->badd(int(rand(4294967296)));
  push @cases, [$c, $x];
}
my $bad = 0; my $zbad = 0; my $neg = 0; my $nonneg = 0;
my $minr = Math::BigInt->new(0); my $maxr = Math::BigInt->new(0);
my $minr_gt_mp = 1; my $maxr_lt_p = 1;
my $top_bad = 0; my $carry18_bad = 0; my $mask_bad = 0;
my $c29_bad = 0;
for my $case (@cases) {
  my ($c, $x) = @$case;
  my $P = $c->copy->bmul($x);
  my @d = digits($P->copy, 6);
  my ($p3, $p4) = @d[3, 4];
  my $low32_p4 = $p4->copy->bmod($K32);
  my $hi32_p3 = $p3->copy->bdiv($K32);
  my $a0 = $low32_p4->copy->bmul($K32)->badd($hi32_p3);
  my $T = $a0->copy->badd($p3)->badd(1);
  my $carry17 = $T->copy->bdiv($B);
  my $mulhi16 = $p4->copy->bdiv($K32);
  my $qest = $mulhi16->copy->badd($p4)->badd($carry17);
  my $carry18 = $qest->copy->bdiv($B);
  my $q = $qest->copy->bmod($B);
  my $r = $P->copy->bsub($q->copy->bmul($p));
  my $s = $r->is_neg ? 1 : 0;
  $neg += $s; $nonneg += 1 - $s;
  # exact bounds -p <= r < p
  if ($r->bcmp($p) >= 0 || $r->bcmp($p->copy->bneg) < 0) {
    $bad++; print "OUT OF BOUND r\n" if $bad < 5;
  }
  $minr_gt_mp = 0 if $r->bcmp($p->copy->bneg) < 0;
  $maxr_lt_p = 0 if $r->bcmp($p) >= 0;
  $minr = $r->copy if $r->bcmp($minr) < 0;
  $maxr = $r->copy if $r->bcmp($maxr) > 0;
  $carry18_bad++ if !$carry18->is_zero;
  # two's-complement 5-word representation of r (B^5 modulus)
  my $r5 = $r->copy->bmod($B5);
  $r5->badd($B5) if $r5->is_neg;
  my @rd = digits($r5->copy, 5);
  my $s29 = $rd[4];
  my $expected_top = $s ? $B->copy->bsub(1) : Math::BigInt->new(0);
  $top_bad++ if $s29->bcmp($expected_top) != 0;
  # correction z: r < 0 -> r + p, else r
  my $z = $s ? $r->copy->badd($p) : $r->copy;
  if ($z->bcmp(Math::BigInt->new(0)) < 0 || $z->bcmp($p) >= 0) {
    $zbad++; print "z range bad\n" if $zbad < 5;
  }
  my $zrel = $z->copy->bsub($P);
  $zbad++ if !$zrel->copy->bmod($p)->is_zero;
  my $maskv = $s ? $M32 : Math::BigInt->new(0);
  $mask_bad++ if $maskv->bcmp($M32) > 0;
  $c29_bad++ if $s != ($s29->bcmp($B->copy->bsub(1)) == 0 ? 1 : 0);
}
print "cases=", scalar(@cases), " bad=$bad zbad=$zbad carry18_bad=$carry18_bad top_bad=$top_bad c29_bad=$c29_bad\n";
print "sign_split neg=$neg nonneg=$nonneg\n";
print "bounds min_r_ge_neg_p=$minr_gt_mp max_r_lt_p=$maxr_lt_p\n";
print "min_r=$minr\nmax_r=$maxr\n";
