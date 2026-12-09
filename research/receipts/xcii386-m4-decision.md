# XCII.386 — The `?cc` existential is decided, not left unresolved

Task: **T11.65.8b (P1)**.
Tools: `tools/go_addmulvvw_concrete_gate.ml`,
`tools/run_go_addmulvvw_concrete_gate.sh`.
Frozen input (untouched): `research/specs/go-addmulvvw-statement-r2.txt`.
Superseded input (untouched): `research/specs/go-addmulvvw-statement.txt`.

## 1. The defect

After T11.65.8 the per-vector taxonomy had `witness_failed_unresolved` for a
false ground term under `?cc`. That label was produced by substituting the
*true* carry sequence into the existential body and evaluating. For M4 (flip
`+ cc i` to `- cc i`) the true sequence fails on every vector, so M4 was
`W` on V3_max/V4_carry, yet `--mutate` still printed
`MUTATE_RESULT: no defective survivors` and exited 0. An existential that was
never decided was being counted as settled.

The existential in the frozen statement is

```
?cc. cc 0 = 0 /\
     cc 16 = val (read (memory :> bytes64 (word_add stk (word 32))) s') /\
     (!i. i < 16 ==>
        val (read (memory :> bytes64 (word_add z (word (8 * i)))) s') +
          2 EXP 64 * cc (i + 1) =
          zi i + xi i * yv + cc i /\
        cc (i + 1) < 2 EXP 64)
```

For a fixed vector `z'`, `z`, `x`, `yv` and the terminal value
`c = val (read … stk+32)` are concrete. `cc 0` is pinned by the base equation,
and each recurrence is affine in `cc (i+1)`: the standard body gives it the
coefficient `2^64`, and with `cc i` already fixed it has the unique solution

```
cc (i+1) = (zi i + xi i * yv ± cc i - z'_i) / 2^64 .
```

## 2. The decision procedure

`decide_exists` in `tools/go_addmulvvw_concrete_gate.ml`:

1. reads `W` from the universal's own antecedent `i < W` (16 here);
2. takes `cc 0 = a` as the base and evaluates `a`; rejects it outside
   `[0, 2^64)`;
3. for `i = 0 … W-1` substitutes `i` into the universal, isolates the
   occurrence of `cc (i+1)` (the equation must contain it exactly once, with a
   nonzero coefficient), evaluates the other side, and requires the unique
   candidate `q` to be (a) an integer, (b) `0 <= q < 2^64`, and (c) accepted by
   the statement's own `cc (i+1) < 2^64` conjunct;
4. checks every terminal/other pin `cc j = t` against the forced value; a pin
   at an index beyond the recurrence range (e.g. `cc 16` under M5's window 15)
   is a free witness cell and is assigned by the pin, not treated as a
   contradiction;
5. re-evaluates each instantiated recurrence and bound against the final
   sequence.

**Why this is a decision, not a truncated search.** The index range is exactly
`0 … W` from the statement's own `!i. i < W`; there is no other index. `cc 0`
is fixed, and every `cc (i+1)` is the unique solution of a linear equation in
one unknown, so the entire sequence is forced. Any witness satisfying the base
and the recurrences must equal that one sequence; hence checking its
integrality, range, the statement's bound, and the terminal pin is exhaustive.
If any check fails the existential is unsatisfiable for that vector. Nothing is
searched and nothing is truncated.

The recurrence is over HOL `num`, so `zi i + xi i * yv − cc i` is *truncated*
subtraction. The procedure evaluates the RHS through the kernel
(`interp` + `NUM_REDUCE_CONV`), so the saturation at 0 is honoured rather than
replaced by integer subtraction.

## 3. M4 is refuted at V3_max (and V4_carry)

`--mutate` now prints, for the chosen instance:

```
M4_DECISION V3_max forward=concrete_refutes reverse=concrete_refutes => REFUTED, order-independent
  FORCED i=1: 340282366920938463408034375210639556610 is not divisible by the cc2 coefficient 18446744073709551616 (forced cc0=0 cc1=18446744073709551615)
```

The forced prefix is `cc0 = 0`, `cc1 = 2^64 − 1`. The arithmetic at `i = 1`:

- `V3_max`: `z_i = x_i = yv = M = 2^64 − 1`.
  `T = zi + xi·yv = M(M+1) = B^2 − B` with `B = 2^64`.
  `z'_0 = 0`, `cc1 = T / B = B − 1 = M`.
  `z'_1 = (T + cc1) mod B = M`.
  Flipped recurrence at `i = 1`: `cc2 = (T − cc1 − z'_1) / B`
  `= (M² − M)/(B) = M(M−1)/B`, and `v₂(M(M−1)) = v₂(M−1) = 1`, so `B ∤ M(M−1)`.
  No integer `cc2` exists; the forced sequence cannot continue.
- `V4_carry`: `z_i = 1`, `x_i = yv = M`. The `i = 1` residue is
  `B² − 3B + 4 = 4(2^126 − 3·2^62 + 1)`, whose `2`-adic valuation is 2, so
  again `B ∤ residue`.

M4 is therefore **unsatisfiable** at V3_max (and V4_carry), i.e.
`concrete_refutes`. It remains `witness_satisfies` on V0_falsifier, V1_zero,
V2_single and V5_beyond16 (there the all-zero sequence is a witness), which is
why it is the vector set, not any single vector, that settles it.

## 4. M8 and M5 under the same procedure

- **M8** (`cc 0 = 0` → `cc 0 = 1`): the base pins `cc0 = 1`, so at `i = 0`
  the candidate is `(T_0 + 1 − z'_0)/B = cc_true(1) + 1/B`, never integral.
  All six vectors are `concrete_refutes`; M8 is no longer `W`.
- **M5** (window `i < 15`): the recurrence forces `cc1 … cc15`; `cc16` is
  outside that range and the terminal pin assigns it. The existential is
  satisfiable on every vector, so the taxonomy still falls through to the
  proof-backed `EQUIVALENT(M5_EQUIVALENCE)`. Treating a free cell as a
  contradiction would have wrongly turned M5 into a survivor.

## 5. Regression controls (inside `--mutate`)

A deliberately satisfiable existential control replaces the terminal equality
with the tautology `cc 16 = cc 16`, so it is satisfied by the true carry
sequence on every vector. It must be `SATISFIABLE`, not refuted:

```
DECISION_CONTROL CTL_SAT V0_falsifier=A V1_zero=A V2_single=A V3_max=A V4_carry=A V5_beyond16=A => SATISFIABLE
```

The chosen M4 instance is evaluated from `vectors` and from `List.rev
vectors`; both must give `concrete_refutes` (the line in §3). A change in
vector ordering therefore cannot flip the decision.

## 6. Mutation table (`--mutate`)

`tools/run_go_addmulvvw_concrete_gate.sh --mutate`, exit code **0**.
`A` = `witness_satisfies`, `R` = `concrete_refutes`,
`X` = `unsupported`.

```
MUTROW M4 V0_falsifier=A V1_zero=A V2_single=A V3_max=R V4_carry=R V5_beyond16=A real=REJECT => REJECTED
MUTROW M5 V0_falsifier=A V1_zero=A V2_single=A V3_max=A V4_carry=A V5_beyond16=A real=ACCEPT => EQUIVALENT(M5_EQUIVALENCE)
MUTROW M8 V0_falsifier=R V1_zero=R V2_single=R V3_max=R V4_carry=R V5_beyond16=R real=REJECT => REJECTED
```

The count line now names every class, including survivors, and `--mutate`
exits 0 only when the survivor count is zero:

```
MUTATE_RESULT: no survivors (9 mutants; 6 refuted, 2 unsupported, 1 equivalent, 0 survivors, 0 unresolved, 0 unparseable)
=== MUTATION_GATE_OK ===
```

If a mutant were undecidable it would be counted in `survivors` (and the line
would say `survivors present`), so `--mutate` would exit non-zero. The count
line can no longer hide an unresolved mutant behind "no defective survivors".

## 7. `--selftest` (old REJECT, r2 ACCEPT)

```
VERDICT /mnt/1tb_kingston/Tekmerion/research/specs/go-addmulvvw-statement.txt = REJECT (premises: arithmetic=5/5 uninterpreted=5 [nonoverlapping x5])
VERDICT /mnt/1tb_kingston/Tekmerion/research/specs/go-addmulvvw-statement-r2.txt = ACCEPT (premises: arithmetic=7/7 uninterpreted=6 [nonoverlapping x6])
=== SELFTEST old=REJECT new=ACCEPT falsifier=V0_falsifier ===
=== CONCRETE_GATE_OK ===
```

Exit code 0. The bare `--selftest` form (no paths) now uses the two statement
paths above, so the runner command is `--selftest` exactly.

`--selftest-interpretation` also passes: M8 is decided
`concrete_refutes` on every vector, never `witness_failed_unresolved`:

```
EXISTENTIAL_TAXONOMY: M8 decided by the forced recurrence: concrete_refutes, never witness_failed
=== INTERPRETATION_GATE_OK ===
```

`--selftest-m5-variant` still passes (`M5_window14` is a SURVIVOR, not excused;
M5 is `EQUIVALENT(M5_EQUIVALENCE)`), exit code 0.

## 8. Reproducibility

Frozen digests, before the work and after it (unchanged):

```
before: bd9cb0b79aec20de16ca119a1cbdf06fc7ec92578a7116c7dcad75f463e8730f  research/specs/go-addmulvvw-statement-r2.txt
after:  bd9cb0b79aec20de16ca119a1cbdf06fc7ec92578a7116c7dcad75f463e8730f  research/specs/go-addmulvvw-statement-r2.txt
        9bb06238e5693ef1ea60036a76b95cf67fab46bf9df914277f1072403444121e  research/specs/go-addmulvvw-statement.txt
```

`free -g` before the runs (the 12G cap is below one third of available):

```
               total        used        free      shared  buff/cache   available
Mem:             125          29          86           0          10          96
```

`tools/cap.sh` summary lines (runner, one process at a time):

```
mutate              cap.sh: group=2988964 rc=0 sampled_group_peak_rss_kb=70776 max_process_vmhwm_kb=70776
selftest            cap.sh: group=2990064 rc=0 sampled_group_peak_rss_kb=68852 max_process_vmhwm_kb=68852
selftest-interp     cap.sh: group=2990397 rc=0 sampled_group_peak_rss_kb=69116 max_process_vmhwm_kb=69116
```

Reproduce:

```
tools/run_go_addmulvvw_concrete_gate.sh --mutate
tools/run_go_addmulvvw_concrete_gate.sh --selftest
tools/run_go_addmulvvw_concrete_gate.sh --selftest-interpretation
```

## 9. Files

- `tools/go_addmulvvw_concrete_gate.ml` — `decide_exists` (forced recurrence,
  integrality/range/bound/terminal checks), the satisfiable control, the
  order-independence check, survivor-aware `--mutate` classification and count
  line, and the M8 taxonomy update.
- `tools/run_go_addmulvvw_concrete_gate.sh` — prints the
  `DECISION_CONTROL`/`M4_DECISION`/`FORCED` lines and accepts a bare
  `--selftest`.
- `research/specs/mutants/M1.txt … M9.txt` — regenerated deterministically by
  `--mutate`; contents unchanged.
- `TODO.md` — T11.65.8b.
- This receipt.
