# XCII.509 — residual-directed invariant placement prototype (T11.90.6, P0)

- **Repository / branch:** `/mnt/1tb_kingston/Tekmerion`, `staging` (checked out).
- **Date:** 2026-12-11.
- **Scope (new only):** `dev/invariant_placement/README.md`,
  `dev/invariant_placement/placement.py`, `dev/invariant_placement/demo.py`,
  `dev/invariant_placement/test_placement.py`, this receipt.
- **Tools:** Python 3 standard library only. No network, no cargo, no HOL, no
  kernel. Nothing committed, pushed, or tagged.
- **Task:** T11.90.6, P0 research prototype — residual-directed invariant
  **placement** for the class-A schedule residual (XCII.483 §5, XCII.492).

## Honest label

A **development prototype over a hand-built abstract model**. It is derived from
the receipt (the emitted order `mov r13,r14; add rsi,8; cmp r10,rdi;
mov r14,r15; jb`), not from the real instruction stream. It does **not**
construct a proof, **does not** run the kernel, and **does not** change
coverage. It decides a placement question on the abstract model only; it does
not establish that the later cut actually closes any reordered variant.

## 1. What was built

`dev/invariant_placement/placement.py` implements:

- a tiny CFG of accumulator-word instruction nodes (`mov`, `add`, `adc`, `sub`,
  `sbb`, `mul` low/high opaque, `cmp`, `jb`, `jmp`, `halt`) with an `END`
  sentinel; an unknown opcode raises `UnknownInstruction` rather than being
  guessed;
- a symbolic interpreter producing symbolic affine forms (`Affine`) at any cut,
  seeding loop-carried registers with fresh opaque symbols;
- `residual(program, cut, invariant)` returning
  `difference = alpha(a14b) - I_expected` (= `R14 - R15`) plus the score
  `(monomials, contributions_equal)`, where `contributions_equal` is the
  structural fact `a13b == a14b`;
- `select_cut(program, invariant)` which refuses cuts that do not intercept
  every entry-to-exit path (explicit reachability path check), refuses cuts
  whose residual proves the two carried words equal, and selects the cut with
  the fewest residual monomials, ties broken by program order;
- `check_obligations(...)` reporting initialisation, preservation, exit and a
  structural termination check.

`dev/invariant_placement/demo.py` builds the class-A model, prints the residuals
at the old cut and the later cut, the full cut-evaluation table, the selected
cut, the four obligations, and a negative control (two disjoint exit branches
that no candidate cut intercepts) whose selection is refused.

## 2. Commands and verbatim outputs

### 2.1 Unit tests

```
$ python3 -m unittest discover -s dev/invariant_placement -p 'test_*.py' 2>&1 | tail -20
................
----------------------------------------------------------------------
Ran 16 tests in 0.002s

OK
```

16 tests, all passing.

### 2.2 Demo

```
$ python3 dev/invariant_placement/demo.py 2>&1 | tail -40
cut n11 outer_head[7] mov R14 R15: a13b=L14 + cf_5 + mulHi_4 | a14b=L14 + cf_5 + mulHi_4 | expected(R15)=L15 + cf_6 | residual=L14 - L15 + cf_5 - cf_6 + mulHi_4 (monomials=5, contributions_equal=True)

later cut (after the promotion mov r14,r15)
  cut n12 outer_head[8] jb outer_head: a13b=L14 + cf_5 + mulHi_4 | a14b=L15 + cf_6 | expected(R15)=L15 + cf_6 | residual=0 (monomials=0, contributions_equal=False)

== cut evaluation (select_cut) ==
   n0  start[0] mov R13 X0                                  refused: does not intercept every entry->exit path
   n1  start[1] mov R14 X1                                  refused: does not intercept every entry->exit path
   n2  start[2] mov R15 X2                                  refused: does not intercept every entry->exit path
   n3  start[3] jmp outer_head                              refused: does not intercept every entry->exit path
   n4  outer_head[0] mul R12 R11 R8 R9                      admissible: monomials=2 contributions_equal=False
   n5  outer_head[1] add R13 R12                            admissible: monomials=2 contributions_equal=False
   n6  outer_head[2] adc R14 R11                            admissible: monomials=2 contributions_equal=False
   n7  outer_head[3] adc R15 0                              admissible: monomials=4 contributions_equal=False
   n8  outer_head[4] mov R13 R14                            admissible: monomials=5 contributions_equal=False
   n9  outer_head[5] add rsi 8                              refused: residual proves a13b == a14b (transport premise fails)
   n10 outer_head[6] cmp r10 rdi                            refused: residual proves a13b == a14b (transport premise fails)
   n11 outer_head[7] mov R14 R15                            refused: residual proves a13b == a14b (transport premise fails)
-> n12 outer_head[8] jb outer_head                          admissible: monomials=0 contributions_equal=False
   n13 exit[0] sub R10 R14                                  admissible: monomials=0 contributions_equal=False
   n14 exit[1] sbb R11 R13                                  admissible: monomials=0 contributions_equal=False
   n15 exit[2] halt                                         admissible: monomials=0 contributions_equal=False
   n16 END                                                  refused: does not intercept every entry->exit path

selected cut: n12 outer_head[8] jb outer_head
reason: fewest residual monomials (0) among 9 admissible cuts; ties broken by program order

== obligations ==
initialisation holds       at entry n4 outer_head[0] mul R12 R11 R8 R9: a13b=L13, a14b=L14 (distinct=True)
preservation   holds       at selected cut n12 outer_head[8] jb outer_head: residual=0, distinct=True
exit           holds       at exit n15 exit[2] halt: residual=0, distinct=True
termination    structural  counter rsi advances by +8 per iteration and the loop branch tests it (structural check only, not a termination proof)

== negative control: no cut intercepts all paths ==
candidate n2 right[0] add R13 R14
candidate n4 left[0] sub R13 R14
selection refused: no cut satisfies placement obligations (right[0] add R13 R14 -> refused: does not intercept every entry->exit path; left[0] sub R13 R14 -> refused: does not intercept every entry->exit path)

== boundary ==
development prototype over a hand-built abstract model derived from the XCII.483/XCII.492 receipt. It does not construct a proof, does not run the kernel and does not change coverage.
```

The later cut (`n12`, after `mov r14,r15`) is selected. At the old cut (`n11`,
before the promotion) `a13b = a14b` and the residual has 5 monomials; at `n12`
`a13b != a14b` and the residual is zero. The start-block cuts and `END` are
refused for not intercepting every entry-to-exit path.

### 2.3 Byte-compile

```
$ python3 -m py_compile dev/invariant_placement/*.py
```

No output; exit status 0.

### 2.4 Working tree

```
$ git status --short
?? dev/invariant_placement/
?? research/receipts/xcii509-invariant-placement.md
```

Only the new `dev/invariant_placement/**` files and this receipt are new.

## 3. Test inventory (16)

1. `test_old_cut_contributions_equal` — at the old cut `a13b == a14b` (and 5 monomials).
2. `test_old_cut_residual_nonzero` — the old-cut residual is non-zero.
3. `test_later_cut_contributions_distinct` — after the promotion the words differ.
4. `test_later_cut_residual_zero` — the later-cut residual is the zero form.
5. `test_selection_selects_later_cut` — `select_cut` returns the later cut.
6. `test_old_cut_refused_as_equal` — the old cut is recorded as refused (`a13b == a14b`).
7. `test_epilogue_cuts_intercept_all_paths` — both epilogue cuts intercept all paths.
8. `test_cut_before_loop_refused` — a pre-loop cut fails interception and is refused.
9. `test_cut_after_exit_refused` — the `END` cut is refused.
10. `test_negative_control_refused` — no candidate intercepts both branches; refused.
11. `test_deterministic_tie_break` — repeated runs agree and the lowest-uid zero-residual cut wins.
12. `test_unknown_instruction_refused` — an unsupported opcode raises `UnknownInstruction`.
13. `test_unknown_instruction_refused_by_selector` — the selector propagates the refusal.
14. `test_affine_algebra` — normalisation, cancellation, scaling, monomial count.
15. `test_mov_add_adc_sub_sbb_mul` — interpreter semantics for each supported opcode.
16. `test_four_obligations` — initialisation/preservation/exit hold; termination is structural.

## 4. Limitations and honest boundary

- The model is **hand-built** from the receipt's emitted order; it is not the
  real x86 instruction stream and is not validated against the kernel.
- The symbolic interpreter supports the opcodes needed for the `madd`
  inner/outer epilogue shape. Any other opcode is refused (`UnknownInstruction`);
  the prototype never guesses an identity.
- The reported residual factors out the positive `RADIX = 2**64` window factor;
  the monomial count is unchanged by it.
- `preservation` is evaluated at the selected cut, not as a full fixpoint over
  arbitrary iteration counts; `termination` is a structural counter-advance
  check, not a termination proof.
- The prototype does **not** construct a proof, does **not** run the kernel, and
  does **not** change coverage. It makes no claim that moving the cut closes any
  of the nine reordered variants.
