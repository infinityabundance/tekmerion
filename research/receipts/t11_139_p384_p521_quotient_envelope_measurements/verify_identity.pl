#!/usr/bin/perl
# Exact rational verification and reduction of quotient-error forms.
# Math::BigInt only (fraction-free integer vectors); no floating point.
use strict; use warnings; use Math::BigInt;
use lib '.';
require './research/receipts/t11_139_p384_p521_quotient_envelope_measurements/qelim.pl';
sub BI { Math::BigInt->new($_[0]) }
sub p2 { Math::BigInt->new(2)->bpow($_[0]) }
my $p256 = p2(256) - p2(224) + p2(192) + p2(96) - 1;
my $p384 = p2(384) - p2(128) - p2(96) + p2(32) - 1;
my $p521 = p2(521) - 1;
my %P = (p256=>$p256, p384=>$p384, p521=>$p521, p256_alt=>$p256);

my $dir = 'research/receipts/t11_139_p384_p521_quotient_envelope_measurements';

sub read_tsv {
  my ($file) = @_;
  open my $fh, '<', $file or die "open $file: $!";
  my @out;
  while (<$fh>) { chomp; my @f = split /\t/, $_, -1; push @out, \@f; }
  close $fh; return \@out;
}
sub slurp { open my $fh, '<', $_[0] or die $!; local $/; my $s=<$fh>; close $fh; chomp $s; return $s; }
sub load_sys {
  my ($prefix) = @_;
  my %rows;
  for my $m (@{read_tsv("${prefix}_rowmeta.tsv")}) {
    my ($idx,$const,$th) = @$m;
    $rows{$idx} = {idx=>$idx, const=>$const, th=>$th, atoms=>[]};
  }
  for my $t (@{read_tsv("${prefix}_rows.tsv")}) {
    my ($idx,$atom,$coeff)=@$t; push @{$rows{$idx}->{atoms}}, [$atom,$coeff];
  }
  my @order = sort { $a <=> $b } keys %rows;
  my $mk = sub { my ($f,$c)=@_; {atoms=>read_tsv($f), const=>slurp($c)} };
  return {
    rows=>[map {$rows{$_}} @order],
    residual=>$mk->("${prefix}_residual.tsv","${prefix}_residual_const.txt"),
    target=>$mk->("${prefix}_target.tsv","${prefix}_target_const.txt"),
    free=>read_tsv("${prefix}_free.tsv"),
    bounds=>read_tsv("${prefix}_bounds.tsv"),
  };
}
sub form_combine {
  my ($f, $g, $scale) = @_; # f + scale*g with integer/huge decimal coeffs
  my %acc;
  for my $t (@{$f->{atoms}}) { $acc{$t->[0]} = ($acc{$t->[0]}//BI(0))->copy->badd(BI($t->[1])); }
  for my $t (@{$g->{atoms}}) { $acc{$t->[0]} = ($acc{$t->[0]}//BI(0))->copy->badd(BI($t->[1])->copy->bmul(BI($scale))); }
  my @at;
  for my $k (sort keys %acc) { push @at, [$k, $acc{$k}->bstr] unless $acc{$k}->is_zero; }
  my $c = BI($f->{const})->copy->badd(BI($g->{const})->copy->bmul(BI($scale)));
  return {atoms=>\@at, const=>$c->bstr};
}
sub form_scale {
  my ($f, $scale) = @_;
  my @at = map { [$_->[0], BI($_->[1])->copy->bmul(BI($scale))->bstr] } @{$f->{atoms}};
  return {atoms=>\@at, const=>BI($f->{const})->copy->bmul(BI($scale))->bstr};
}
sub form_scaled_atom {
  my ($atom, $scale, $const) = @_;
  return {atoms=>[[$atom, $scale]], const=>$const};
}
sub form_print {
  my ($label, $f) = @_;
  my @p = map { "$_->[1] * $_->[0]" } @{$f->{atoms}};
  print "$label: const=$f->{const} terms=[" . join(" ; ", @p) . "]\n";
}

for my $name (qw(p384_alt p521_alt p256 p256_alt)) {
  next if $ARGV[0] && $ARGV[0] ne $name;
  my $mod = $P{$name =~ /^p384/ ? 'p384' : $name =~ /^p521/ ? 'p521' : 'p256'};
  my $sys = load_sys("$dir/$name");
  # atoms universe
  my (@atoms, %idx);
  my $intern = sub { my $a=shift; if(!exists $idx{$a}){ $idx{$a}=scalar(@atoms); push @atoms,$a; } };
  $intern->($_->[0]) for map { @{$_->{atoms}} } @{$sys->{rows}};
  for my $f ($sys->{residual}, $sys->{target}) { $intern->($_->[0]) for @{$f->{atoms}}; }
  $intern->($_->[0]) for @{$sys->{bounds}};
  my $n = scalar(@atoms);
  my @free_names = map { $_->[0] } @{$sys->{free}};
  print "=== $name natoms=$n rows=" . scalar(@{$sys->{rows}}) . " ===\n";
  my $basis = qelim::build_basis($sys->{rows}, \%idx, $n, undef);
  my $basis_skipfree = qelim::build_basis($sys->{rows}, \%idx, $n, \@free_names);
  print "Q_BASIS rank=" . scalar(@$basis) .
        " rank_skipfree=" . scalar(@$basis_skipfree) . "\n";
  # verify target - residual is in row span
  my $diff = form_combine($sys->{target}, $sys->{residual}, -1);
  my ($v, $den) = qelim::reduce_form($basis, $diff, \%idx, $n);
  my @nzj = grep { !$v->[$_]->is_zero } (0..$n);
  print "IDENTITY target_minus_residual_in_Q_row_span: " . (@nzj ? "NO nz=" . scalar(@nzj) : "YES") . "\n";
  for my $j (@nzj) {
    my $nm = $j == $n ? 'CONST' : $atoms[$j];
    print "  ID_NZ $nm = " . $v->[$j]->bstr . " / " . $den->bstr . "\n";
  }
  my ($vs, $dens) = qelim::reduce_form($basis_skipfree, $diff, \%idx, $n);
  my @nzs = grep { !$vs->[$_]->is_zero } (0..$n);
  print "IDENTITY_SKIPFREE_REDUCTION: " . (@nzs ? "nonzero=" . scalar(@nzs) : "ZERO") . "\n";
  # derive d_form and w_form from target: positive product terms are d, negative are -w
  my (@dterms, @wterms);
  for my $t (@{$sys->{target}->{atoms}}) {
    if (BI($t->[1])->is_neg) {
      push @wterms, [$t->[0], BI($t->[1])->copy->bneg->bstr];
    } else {
      push @dterms, [$t->[0], $t->[1]];
    }
  }
  my $d_form = {atoms=>\@dterms, const=>$sys->{target}->{const}};
  my $w_form = {atoms=>\@wterms, const=>"0"};
  # Check target == d - w
  my $dw_diff = form_combine($sys->{target}, form_scale($w_form, -1), -1); # target - (d - w)? compute target - d + w
  my $dw_check = form_combine($sys->{target}, $d_form, -1); # target - d
  $dw_check = form_combine($dw_check, $w_form, 1);
  my $dw_nz = grep { !$_->{atoms} || @{$_->{atoms}} } ();
  # simply check form_scaled: target + w == d
  my $td = form_combine($sys->{target}, $w_form, 1);
  my $ddiff = form_combine($td, $d_form, -1);
  print "TARGET_IS_D_MINUS_W: " . (@{$ddiff->{atoms}}==0 && $ddiff->{const} eq "0" ? "YES" : "NO") . "\n";
  # candidate quotient forms to reduce
  my @qs;
  if ($name eq 'p384_alt') {
    push @qs, ['q_sum_s30', form_scaled_atom('&(val sum_s30)', '1', '0')];
    push @qs, ['q_sum_s30_minus1', form_scaled_atom('&(val sum_s30)', '1', '-1')];
    push @qs, ['q_mulhi_s27_plus1', form_scaled_atom('&(val mulhi_s27)', '1', '1')];
    push @qs, ['q_mulhi_s27', form_scaled_atom('&(val mulhi_s27)', '1', '0')];
  } elsif ($name eq 'p256') {
    push @qs, ['q_sum_s18', form_scaled_atom('&(val sum_s18)', '1', '0')];
    push @qs, ['q_sum_s18_minus1', form_scaled_atom('&(val sum_s18)', '1', '-1')];
    push @qs, ['q_sum_s10', form_scaled_atom('&(val sum_s10)', '1', '0')];
  } elsif ($name eq 'p256_alt') {
    push @qs, ['q_sum_s28', form_scaled_atom('&(val sum_s28)', '1', '0')];
    push @qs, ['q_sum_s28_minus1', form_scaled_atom('&(val sum_s28)', '1', '-1')];
    push @qs, ['q_sum_s20', form_scaled_atom('&(val sum_s20)', '1', '0')];
  } elsif ($name eq 'p521_alt') {
    my $h = '&(val (word_subword (word_join sum_s45 sum_s44) (9,64)))';
    push @qs, ['q_h_join_subword', form_scaled_atom($h, '1', '0')];
    push @qs, ['q_h_plus1', form_scaled_atom($h, '1', '1')];
    my $qeff = {atoms=>[
        ['&(val mulhi_s42)', p2(55)->bstr],
        ['&(bitval carry_s44)', p2(55)->bstr],
        ['&(val (word_ushr sum_s44 9))', '1'],
        ['&(bitval carry_s60)', '1']], const=>'0'};
    push @qs, ['q_eff_4atom', $qeff];
  }
  for my $qq (@qs) {
    my ($qn, $qf) = @$qq;
    my $pf = form_scale($qf, $mod->bstr);
    my $R = form_combine($d_form, $pf, -1);
    my ($rv, $rd) = qelim::reduce_form($basis, $R, \%idx, $n);
    my $rf = qelim::form_of_vec(\@atoms, $rv, $rd);
    form_print("REDUCED_R[$name:$qn]", $rf);
  }
}
