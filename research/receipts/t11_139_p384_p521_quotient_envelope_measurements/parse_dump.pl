#!/usr/bin/perl
# Parse bounded DBG dump sections from a capture console into canonical TSV.
# Handles pretty-printer newlines inside term strings by joining continuation
# lines (lines not beginning with DBG_) onto the current DBG record.
# Usage: parse_dump.pl <console.out> <tag> <outprefix>
use strict; use warnings;

my ($console, $tag, $prefix) = @ARGV;
die "usage: parse_dump.pl <console> <tag> <prefix>\n" unless $console && $tag && $prefix;
open my $fh, '<', $console or die "open $console: $!";
my @lines = <$fh>;
close $fh;
chomp @lines;

my $start = -1;
for my $i (0..$#lines) {
  if ($lines[$i] =~ /^DBG_REFUSAL_TAG \| $tag \|/) { $start = $i; last; }
}
die "tag $tag not found in $console\n" if $start < 0;
my $hdr = $lines[$start];
my ($res_atoms_expected) = $hdr =~ /residual_atoms=(\d+)/;
die "no residual_atoms in header: $hdr\n" unless defined $res_atoms_expected;

# Collect records from the header onward until we have seen the expected
# number of trailing DBG_RESIDUAL_BOUND records. Continuation lines of a
# record (pretty-printer breaks inside terms) do not start with DBG_ and are
# concatenated onto the current record until it is flushed at the next
# DBG_ line or console marker line.
my @records; my $cur = "";
my $rbound_seen = 0; my $done = 0;
my $flush = sub {
  my $r = shift;
  return unless length $r;
  push @records, $r;
  if ($r =~ /^DBG_RESIDUAL_BOUND \|/) {
    $rbound_seen++;
    $done = 1 if $rbound_seen >= $res_atoms_expected;
  }
};
for my $i ($start..$#lines) {
  my $l = $lines[$i];
  if ($l =~ /^DBG_/) {
    $flush->($cur) if length $cur;
    $cur = "";
    last if $done;
    $cur = $l;
  } elsif (length $cur) {
    if ($l =~ /^(ANSWER_EXCEPTION|===|Searching|Stepping|cap\.sh|TACTIC)/) {
      $flush->($cur); $cur = "";
      last if $done;
    } else {
      $cur .= $l;
    }
  }
}
$flush->($cur) if length $cur;

my (@rows, $row, $target, $residual, @bad, @free, @forced, @bounds, @extra, @rbound);
my $lastrow = -1;
for my $l (@records) {
  if ($l =~ /^DBG_ROW_INDEX \| (\d+)$/) { $lastrow = $1; }
  elsif ($l =~ /^DBG_ROW_TH \| (.*)$/s) {
    $row = {idx => $lastrow, th => $1, atoms => [], const => undef};
    push @rows, $row;
  }
  elsif ($l =~ /^DBG_ROW_ATOM \| (.*) \| (-?\d+)$/s) {
    die "row atom without row\n" unless $row;
    push @{$row->{atoms}}, [$1, $2];
  }
  elsif ($l =~ /^DBG_ROW_CONST \| (-?\d+)$/) {
    die "row const without row\n" unless $row;
    $row->{const} = $1;
  }
  elsif ($l =~ /^DBG_TARGET_ATOM \| (.*) \| (-?\d+)$/s) {
    push @{$target->{atoms}}, [$1, $2];
  }
  elsif ($l =~ /^DBG_TARGET_CONST \| (-?\d+)$/) { $target->{const} = $1; }
  elsif ($l =~ /^DBG_RESIDUAL_ATOM \| (.*) \| (-?\d+)$/s) {
    push @{$residual->{atoms}}, [$1, $2];
  }
  elsif ($l =~ /^DBG_RESIDUAL_CONST \| (-?\d+)$/) { $residual->{const} = $1; }
  elsif ($l =~ /^DBG_BAD \| (.*) \| coeff=(-?\d+) \| lo=(\S+) \| hi=(\S+)$/s) {
    push @bad, [$1, $2, $3, $4];
  }
  elsif ($l =~ /^DBG_FREE \| (.*) \| lo=(\S+) \| hi=(\S+)$/s) {
    push @free, [$1, $2, $3];
  }
  elsif ($l =~ /^DBG_FORCED \| (.*) \| v=(-?\d+)$/s) {
    push @forced, [$1, $2];
  }
  elsif ($l =~ /^DBG_BOUND \| (.*) \| lo=(\S+) \| hi=(\S+)$/s) {
    push @bounds, [$1, $2, $3];
  }
  elsif ($l =~ /^DBG_EXTRA \| (.*)$/s) { push @extra, $1; }
  elsif ($l =~ /^DBG_RESIDUAL_BOUND \| (.*) \| lo=(\S+) \| hi=(\S+)$/s) {
    push @rbound, [$1, $2, $3];
  }
}

die "no rows parsed\n" unless @rows;
for my $r (@rows) { die "row $r->{idx} has no const\n" unless defined $r->{const}; }

# Normalize any residual newlines in atom/TH strings to single spaces for TSV.
sub norm { my $s = shift; $s =~ s/\n/ /g; $s =~ s/  +/ /g; return $s; }

open my $rf, '>', "${prefix}_rows.tsv" or die $!;
open my $rm, '>', "${prefix}_rowmeta.tsv" or die $!;
for my $r (@rows) {
  print $rm join("\t", $r->{idx}, $r->{const}, norm($r->{th})), "\n";
  for my $t (@{$r->{atoms}}) { print $rf join("\t", $r->{idx}, norm($t->[0]), $t->[1]), "\n"; }
}
close $rf; close $rm;

sub dump_lin {
  my ($file, $obj) = @_;
  open my $of, '>', $file or die $!;
  for my $t (@{$obj->{atoms}}) { print $of join("\t", norm($t->[0]), $t->[1]), "\n"; }
  close $of;
}
dump_lin("${prefix}_target.tsv", $target);
open my $tc, '>', "${prefix}_target_const.txt" or die $!; print $tc "$target->{const}\n"; close $tc;
dump_lin("${prefix}_residual.tsv", $residual);
open my $rc, '>', "${prefix}_residual_const.txt" or die $!; print $rc "$residual->{const}\n"; close $rc;
open my $bf, '>', "${prefix}_bad.tsv" or die $!;
for my $b (@bad) { print $bf join("\t", norm($b->[0]), $b->[1], $b->[2], $b->[3]), "\n"; }
close $bf;
open my $ff, '>', "${prefix}_free.tsv" or die $!;
for my $b (@free) { print $ff join("\t", norm($b->[0]), $b->[1], $b->[2]), "\n"; }
close $ff;
open my $fo, '>', "${prefix}_forced.tsv" or die $!;
for my $b (@forced) { print $fo join("\t", norm($b->[0]), $b->[1]), "\n"; }
close $fo;
open my $bo, '>', "${prefix}_bounds.tsv" or die $!;
for my $b (@bounds) { print $bo join("\t", norm($b->[0]), $b->[1], $b->[2]), "\n"; }
close $bo;
open my $rb, '>', "${prefix}_resbounds.tsv" or die $!;
for my $b (@rbound) { print $rb join("\t", norm($b->[0]), $b->[1], $b->[2]), "\n"; }
close $rb;
open my $ex, '>', "${prefix}_extra.txt" or die $!;
print $ex norm($_)."\n" for @extra; close $ex;

# Human-readable canonical system.
open my $hr, '>', "${prefix}_system.txt" or die $!;
printf $hr "TAG %s\nROWS %d\nTARGET_CONST %s\nRESIDUAL_CONST %s\n",
  $tag, scalar(@rows), $target->{const}, $residual->{const};
printf $hr "TARGET TERMS %d\n", scalar(@{$target->{atoms}});
for my $t (@{$target->{atoms}}) { printf $hr "  T  %s * %s\n", $t->[1], norm($t->[0]); }
printf $hr "ROWS:\n";
for my $r (@rows) {
  printf $hr "ROW %d const=%s TH=%s\n", $r->{idx}, $r->{const}, norm($r->{th});
  for my $t (@{$r->{atoms}}) { printf $hr "  R  %s * %s\n", $t->[1], norm($t->[0]); }
}
printf $hr "RESIDUAL TERMS %d\n", scalar(@{$residual->{atoms}});
for my $t (@{$residual->{atoms}}) { printf $hr "  S  %s * %s\n", $t->[1], norm($t->[0]); }
printf $hr "BAD:\n";
for my $b (@bad) { printf $hr "  B  %s coeff=%s lo=%s hi=%s\n", norm($b->[0]), $b->[1], $b->[2], $b->[3]; }
printf $hr "FORCED:\n";
for my $b (@forced) { printf $hr "  F  %s = %s\n", norm($b->[0]), $b->[1]; }
printf $hr "FREE:\n";
for my $b (@free) { printf $hr "  U  %s lo=%s hi=%s\n", norm($b->[0]), $b->[1], $b->[2]; }
printf $hr "RESIDUAL_BOUNDS:\n";
for my $b (@rbound) { printf $hr "  RB %s lo=%s hi=%s\n", norm($b->[0]), $b->[1], $b->[2]; }
close $hr;

print "parsed tag=$tag console=$console rows=" . scalar(@rows) .
      " residual_atoms=" . scalar(@{$residual->{atoms}}) .
      " target_atoms=" . scalar(@{$target->{atoms}}) .
      " bad=" . scalar(@bad) . " prefix=$prefix\n";
