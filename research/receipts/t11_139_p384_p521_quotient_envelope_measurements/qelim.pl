#!/usr/bin/perl
# Exact rational row elimination using fraction-free integer vectors
# (Math::BigInt only; no floating point).  Used to verify the exact identity
# residual = target + row combination and to reduce bound/envelope forms.
package qelim;
use strict; use warnings; use Math::BigInt;
sub BI { Math::BigInt->new($_[0]) }

sub gcd_list {
  my @nums = @_;
  my @nz;
  for my $n (@nums) {
    next if $n->is_zero;
    my $a = $n->copy; $a->babs; push @nz, $a;
  }
  return BI(1) if !@nz;
  my $g = shift @nz;
  for my $x (@nz) { $g = Math::BigInt::bgcd($g, $x); last if $g->bcmp(BI(1)) == 0; }
  return $g;
}
sub normalize {
  my ($vec, $den) = @_;
  # vector entries are BigInt numerator, common positive denominator BigInt
  if ($den->is_zero) {
    my $z = $vec->[0]->copy; $z->bzero;
    return ([ $z ], BI(1));
  }
  my @all = (@$vec, $den);
  my $g = gcd_list(@all);
  if ($g->bcmp(BI(1)) > 0) {
    my @nv;
    for my $x (@$vec) { my $y = $x->copy; $y->bdiv($g); push @nv, $y; }
    my $nd = $den->copy; $nd->bdiv($g);
    if ($nd->is_neg) {
      $nd->bneg;
      for my $y (@nv) { $y->bneg; }
    }
    return (\@nv, $nd);
  }
  my @nv;
  for my $x (@$vec) { push @nv, $x->copy; }
  return (\@nv, $den->copy);
}
sub vec_of_form {
  my ($form, $idx, $n) = @_;
  my @v = map { BI(0) } (0..$n);
  for my $t (@{$form->{atoms}}) {
    my $i = $idx->{$t->[0]};
    $v[$i] = $v[$i]->copy->badd(BI($t->[1]));
  }
  $v[$n] = BI($form->{const});
  return \@v;
}
sub form_of_vec {
  my ($atoms, $vec, $den) = @_;
  my $n = scalar(@$atoms);
  my @terms;
  for my $j (0..$n-1) {
    next if $vec->[$j]->is_zero;
    my $num = $vec->[$j];
    my $d = $den->copy;
    my $g = Math::BigInt::bgcd($num->copy->babs, $d);
    my $nn = $num->copy->bdiv($g); my $dd = $d->copy->bdiv($g);
    my $s = $nn->bstr;
    $s = $dd->is_one ? $s : "$s/$dd";
    push @terms, [$atoms->[$j], $s];
  }
  my $cn = $vec->[$n]; my $cd = $den->copy;
  my $g = Math::BigInt::bgcd($cn->copy->babs, $cd); $g = BI(1) if $g->is_zero;
  my $cnn = $cn->copy->bdiv($g); my $cdd = $cd->copy->bdiv($g);
  my $cs = $cnn->bstr; $cs = $cdd->is_one ? $cs : "$cs/$cdd";
  return { atoms => \@terms, const => $cs };
}
sub build_basis {
  my ($rows, $idx, $n, $skip_free) = @_;
  my @basis;
  for my $r (@$rows) {
    my ($v, $d) = normalize(vec_of_form($r, $idx, $n), BI(1));
    for my $b (@basis) {
      my ($bv, $bd) = @$b;
      my $piv = $b->[2];
      # v[piv]/d eliminate using bv[piv]/bd (normalized b has pivot value 1)
      my $vp = $v->[$piv];
      next if $vp->is_zero;
      # W = bd*v - vp*bv ; den = d*bd  (since b value = bv/bd)
      my @w;
      for my $j (0..$n) {
        my $a = $bd->copy->bmul($v->[$j]);
        my $z = $vp->copy->bmul($bv->[$j]);
        push @w, $a->copy->bsub($z);
      }
      my $nd = $d->copy->bmul($bd);
      ($v, $d) = normalize(\@w, $nd);
    }
    if (defined $skip_free) {
      my $piv = -1;
      for my $j (0..$n-1) {
        if (!$v->[$j]->is_zero) {
          next if grep { $idx->{$_} == $j } @$skip_free;
          $piv = $j; last;
        }
      }
      next if $piv < 0;
      # normalize pivot value to 1: divide value vector by (v[piv]/d)
      # new representation is v / v[piv] (denominator = v[piv])
      my $pv = $v->[$piv]->copy;
      my $neg = $pv->is_neg;
      my @nv;
      for my $x (@$v) { my $y = $x->copy; $y->bneg if $neg; push @nv, $y; }
      my $nd = $pv->copy; $nd->babs;
      ($v, $d) = normalize(\@nv, $nd);
      push @basis, [$v, $d, $piv];
    } else {
      my $piv = -1;
      for my $j (0..$n) { if (!$v->[$j]->is_zero) { $piv = $j; last; } }
      next if $piv < 0;
      my $pv = $v->[$piv]->copy;
      my $neg = $pv->is_neg;
      my @nv;
      for my $x (@$v) { my $y = $x->copy; $y->bneg if $neg; push @nv, $y; }
      my $nd = $pv->copy; $nd->babs;
      ($v, $d) = normalize(\@nv, $nd);
      push @basis, [$v, $d, $piv];
    }
  }
  return \@basis;
}
sub reduce_form {
  my ($basis, $form, $idx, $n) = @_;
  my ($v, $d) = normalize(vec_of_form($form, $idx, $n), BI(1));
  for my $b (@$basis) {
    my ($bv, $bd, $piv) = @$b;
    my $vp = $v->[$piv];
    next if $vp->is_zero;
    my @w;
    for my $j (0..$n) {
      my $a = $bd->copy->bmul($v->[$j]);
      my $z = $vp->copy->bmul($bv->[$j]);
      push @w, $a->copy->bsub($z);
    }
    my $nd = $d->copy->bmul($bd);
    ($v, $d) = normalize(\@w, $nd);
  }
  return ($v, $d, $basis);
}
1;
