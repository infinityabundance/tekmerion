# Receipt — P3: one CERTCUT-style cutpoint, kernel-checked and used

- **Date:** 2026-11-30
- **Files:** `tests/certcut_cutpoint_driver.ml`, `tests/certcut_cutpoint_selftest.sh`
- **Engine:** pinned `.bench/hol-light-stamp2` (`hol.sh` → `ocaml-hol -init hol.ml`), cap 12 G.

## What it demonstrates

Two separate `prove` calls, so both results are kernel-checked:

1. **cutpoint** `!z:num. z + z = 2 * z`;
2. **original statement, unchanged** `!x y. (x + y) + (x + y) = 2 * (x + y)`, closed by
   rewriting with the cutpoint.

The driver then asserts that the final conclusion is `aconv` to the requested statement and that
the final theorem has no hypotheses. A conclusion change or a residual hypothesis is a failure.

This is the mechanism CERTCUT needs: an intermediate fact is proved on its own, then used to
close the original without altering it. It is a minimal demonstration on `num`, **not** yet on a
machine-code obligation — that is P4's scope.

## Measured run

```
$ tools/cap.sh --timeout 900 12G -- tests/certcut_cutpoint_selftest.sh
OK: certcut_cutpoint_selftest
cap.sh: group=2700720 rc=0 sampled_group_peak_rss_kb=113668 max_process_vmhwm_kb=101776
```

HOL Light echoed both theorems, verbatim from the session:

```
val certcut_cutpoint : thm = |- forall z. z + z = 2 * z
val certcut_goal : term = `forall x y. (x + y) + x + y = 2 * (x + y)`
val certcut_thm : thm = |- forall x y. (x + y) + x + y = 2 * (x + y)
```

(The printer drops redundant parentheses; `aconv` against the requested term is what the driver
checks, and it passed.)

## Scope

- The cutpoint is a general fact the original goal does not state, so this is not merely
  `ARITH_TAC` on the original.
- `tests/certcut_cutpoint_selftest.sh` skips cleanly when `.bench/hol-light-stamp2/hol.sh` is
  absent.
- Not a benchmark result: no functional-correctness theorem, no model, no certificate emission.
  It is the smallest honest instance of the CERTCUT mechanism.
