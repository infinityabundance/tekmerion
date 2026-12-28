package spanlib_t38;
# Exact modular row-span analysis over Z/pZ using Math::BigInt only.
# Adapted from the T11.139.28 spanlib.pl method; no floating point.
use strict; use warnings; use Math::BigInt;
sub BI { Math::BigInt->new($_[0]) }

our $P;

sub mmod {
  my ($x) = @_;
  my $r = $x->copy; $r->bmod($P); $r->badd($P) if $r->is_neg;
  return $r;
}
sub invp {
  my ($a0) = @_;
  my $a = mmod($a0);
  die "invp: zero mod p\n" if $a->is_zero;
  my ($t, $nt) = (BI(0), BI(1));
  my ($r, $nr) = ($P->copy, $a->copy);
  while (!$nr->is_zero) {
    my $q = $r->copy->bdiv($nr);
    my ($t2, $r2) = ($t->copy->bsub($q->copy->bmul($nt)),
                     $r->copy->bsub($q->copy->bmul($nr)));
    ($t, $nt) = ($nt, $t2);
    ($r, $nr) = ($nr, $r2);
  }
  die "invp: gcd not 1\n" unless $r->copy->babs->bcmp(BI(1)) == 0;
  return mmod($t);
}

sub read_tsv {
  my ($file) = @_;
  open my $fh, '<', $file or die "open $file: $!";
  my @out;
  while (<$fh>) { chomp; my @f = split /\t/, $_, -1; push @out, \@f; }
  close $fh; return \@out;
}
sub slurp {
  open my $fh, '<', $_[0] or die "open $_[0]: $!";
  local $/; my $s = <$fh>; close $fh; chomp $s; return $s;
}

sub load_sys {
  my ($prefix) = @_;
  my %rows;
  for my $m (@{read_tsv("${prefix}_rowmeta.tsv")}) {
    my ($idx,$const,$th) = @$m;
    $rows{$idx} = {idx=>$idx, const=>$const, th=>$th, atoms=>[]};
  }
  for my $t (@{read_tsv("${prefix}_rows.tsv")}) {
    my ($idx,$atom,$coeff) = @$t;
    push @{$rows{$idx}->{atoms}}, [$atom,$coeff];
  }
  my @order = sort { $a <=> $b } keys %rows;
  my $mkform = sub {
    my ($file,$cfile) = @_;
    return {atoms => read_tsv($file), const => slurp($cfile)};
  };
  my @bounds = map { $_->[0] } @{read_tsv("${prefix}_bounds.tsv")};
  return {
    rows => [ map { $rows{$_} } @order ],
    residual => $mkform->("${prefix}_residual.tsv", "${prefix}_residual_const.txt"),
    target => $mkform->("${prefix}_target.tsv", "${prefix}_target_const.txt"),
    bad => read_tsv("${prefix}_bad.tsv"),
    free => read_tsv("${prefix}_free.tsv"),
    forced => read_tsv("${prefix}_forced.tsv"),
    bounds => read_tsv("${prefix}_bounds.tsv"),
    universe => \@bounds,
  };
}

sub make_ctx {
  my ($sys, $mod) = @_;
  $P = $mod->copy;
  my (@atoms, %idx);
  my $intern = sub {
    my ($a) = @_;
    if (!exists $idx{$a}) { $idx{$a} = scalar(@atoms); push @atoms, $a; }
    return $idx{$a};
  };
  for my $r (@{$sys->{rows}}) { $intern->($_->[0]) for @{$r->{atoms}}; }
  for my $f ($sys->{residual}, $sys->{target}) { $intern->($_->[0]) for @{$f->{atoms}}; }
  $intern->($_) for @{$sys->{universe}};
  $intern->($_->[0]) for @{$sys->{forced}};
  my $n = scalar(@atoms);
  my $vec_of = sub {
    my ($form) = @_;
    my @v = map { BI(0) } (0..$n);
    for my $t (@{$form->{atoms}}) {
      my $i = $idx{$t->[0]};
      my $c = mmod(BI($t->[1]));
      $v[$i] = mmod($v[$i]->copy->badd($c));
    }
    $v[$n] = mmod(BI($form->{const}));
    return \@v;
  };
  my $ctx = {p=>$P, atoms=>\@atoms, idx=>\%idx, n=>$n, vec_of=>$vec_of, basis=>[]};
  my $basis = [];
  for my $r (@{$sys->{rows}}) {
    my $f = {atoms=>$r->{atoms}, const=>$r->{const}};
    $basis = add_forms($ctx, $basis, [$f]);
  }
  $ctx->{basis} = $basis;
  return $ctx;
}

sub reduce_vec {
  my ($ctx, $basis, $v) = @_;
  my $n = $ctx->{n};
  for my $b (@$basis) {
    my ($piv, $bv, $binv, $nz) = @$b;
    my $c = $v->[$piv];
    next if $c->is_zero;
    my $fac = mmod($c->copy->bmul($binv));
    for my $j (@$nz) {
      my $prod = mmod($fac->copy->bmul($bv->[$j]));
      my $nv = $v->[$j]->copy->bsub($prod);
      $v->[$j] = mmod($nv);
    }
  }
  return $v;
}

sub add_forms {
  my ($ctx, $basis_in, $forms) = @_;
  my @basis = @$basis_in;
  my $n = $ctx->{n};
  for my $f (@$forms) {
    my $v = $ctx->{vec_of}->($f);
    reduce_vec($ctx, \@basis, $v);
    my $piv = -1;
    for my $j (0..$n) { if (!$v->[$j]->is_zero) { $piv = $j; last; } }
    next if $piv < 0;
    my $binv = invp($v->[$piv]);
    my @nz = grep { !$v->[$_]->is_zero } (0..$n);
    push @basis, [$piv, $v, $binv, \@nz];
  }
  return \@basis;
}

sub form_of_lin {
  # terms: arrayref of [atom, coeff_string]; value: string (optional 0)
  my ($terms, $value) = @_;
  return { atoms=>$terms, const => defined($value) ? "-$value" : "0" };
}

sub in_span {
  my ($ctx, $basis, $form) = @_;
  my $v = $ctx->{vec_of}->($form);
  reduce_vec($ctx, $basis, $v);
  my $n = $ctx->{n};
  my @nz = grep { !$v->[$_]->is_zero } (0..$n);
  my @names = map { $_ == $n ? "CONST" : $ctx->{atoms}->[$_] } @nz;
  return (scalar(@nz) == 0, scalar(@$basis), $ctx->{n}, \@names);
}

1;
