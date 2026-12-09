# XCII.385 — The specification gate is state-aware and has a verdict taxonomy

Task: **T11.65.8 (P1)**.
Tools: `tools/go_addmulvvw_concrete_gate.ml`,
`tools/run_go_addmulvvw_concrete_gate.sh`.
Frozen input (untouched): `research/specs/go-addmulvvw-statement-r2.txt`.
Superseded input (untouched): `research/specs/go-addmulvvw-statement.txt`.

## 1. The five interpretation gaps

The T11.64.3/T11.65.x gate parsed the postcondition and instantiated it, but
four of its atom interpreters were too permissive and the verdict had only
three outcomes:

1. `atom_bignum` extracted the state argument `st` but never used it, so
   `bignum_from_memory (z,16) s` and `… (z,16) s'` were indistinguishable.
2. `atom_val` searched the interior of the `val` argument for any `word_add`
   and never checked the `read (memory :> bytes64 …)` structure.
3. `parse_post` sliced `(!s'. …)` out of the text and parsed that slice; it
   did not require the slice to be the statement's own `POST` definition.
4. The outer premise conjuncts were never evaluated; only the PRE's bignum
   limb counts were scraped from the text.
5. Any false ground term was reported as `REJECT`, including a false ground
   term under the vector's existential witness.

This revision closes each gap. There is no new axiom, no proof, no network, and
no change under `src/**`.

## 2. State keying (gap 1, mutant M7)

`parse_post` now returns the postcondition's own bound state variable (`s'`,
from `(!s'. POST s' <=> …)`). Every state atom is interpreted through
`require_post_state`, which compares the atom's state argument with that
variable using `aconv`:

```
let require_post_state env what st =
  if env.mode.state_aware && not (aconv st env.post_state) then
    raise (Unsupported (… "state argument %s is not the post-state variable %s" …))
```

The rewrites `bignum_from_memory (a,k) st`, `val (read (memory :> bytes64
addr) st)` and `read RIP/RSP st` all call it before reading a value. The key is
the **state subterm**, not a string match on the expression, and not the
address: a wrong state refuses even when the address and limb count are
identical.

M7 swaps the state argument of the conclusion's bignum atom
(`bignum_from_memory (z,16) s' +` → `bignum_from_memory (z,16) s +`). The two
states `s` (bound in the PRE block) and `s'` (bound in the POST block) have the
same concrete value in the declared interpretation, so a value-only evaluator
cannot tell them apart.

`--selftest-interpretation` evaluates M7 twice, changing only the state check:

```
M7_BEFORE state_aware=false V0_falsifier=A V1_zero=A V2_single=A V3_max=A V4_carry=A V5_beyond16=A real=ACCEPT
M7_AFTER state_aware=true V0_falsifier=X V1_zero=X V2_single=X V3_max=X V4_carry=X V5_beyond16=X real=REJECT
TAXONOMY M7 V0_falsifier = unsupported :: atom_bignum: state argument s is not the post-state variable s'
TAXONOMY M7 V1_zero = unsupported :: atom_bignum: state argument s is not the post-state variable s'
TAXONOMY M7 V2_single = unsupported :: atom_bignum: state argument s is not the post-state variable s'
TAXONOMY M7 V3_max = unsupported :: atom_bignum: state argument s is not the post-state variable s'
TAXONOMY M7 V4_carry = unsupported :: atom_bignum: state argument s is not the post-state variable s'
TAXONOMY M7 V5_beyond16 = unsupported :: atom_bignum: state argument s is not the post-state variable s'
```

The specific refusal names the atom and both states. M7 is caught **because**
the state argument is used; with the state check off it is accepted by every
vector.

## 3. Full memory-read structure (gap 2, mutant M9)

`atom_val_strict` verifies every level of

```
val (read (memory :> bytes64 (word_add base (word off))) st)
```

in that order: `val` applied to a `read`; the `read` argument is
`memory :> size addr`; the access operator is `:>`; the object is `memory`;
the size is exactly `bytes64`; the address is `word_add base (word off)`; and
the state is the postcondition's state. Any other shape raises `Unsupported`
with the offending subterm. It no longer searches for a `word_add` anywhere
inside the read.

M9 changes the first postcondition read from `bytes64` to `bytes8`. With the
old address scan (`strict_read=false`) it is read as if it were `bytes64`; with
the full structural check it is refused by `atom_val`:

```
M9_BEFORE strict_read=false V0_falsifier=A V1_zero=A V2_single=A V3_max=A V4_carry=A V5_beyond16=A real=ACCEPT
M9_AFTER strict_read=true V0_falsifier=X V1_zero=X V2_single=X V3_max=X V4_carry=X V5_beyond16=X real=REJECT
TAXONOMY M9 V0_falsifier = unsupported :: atom_val: memory read is bytes8, not bytes64
TAXONOMY M9 V1_zero = unsupported :: atom_val: memory read is bytes8, not bytes64
TAXONOMY M9 V2_single = unsupported :: atom_val: memory read is bytes8, not bytes64
TAXONOMY M9 V3_max = unsupported :: atom_val: memory read is bytes8, not bytes64
TAXONOMY M9 V4_carry = unsupported :: atom_val: memory read is bytes8, not bytes64
TAXONOMY M9 V5_beyond16 = unsupported :: atom_val: memory read is bytes8, not bytes64
```

## 4. `parse_post` validates the predicate definition (gap 3)

`parse_post` now parses the whole statement text up to and including the
postcondition block **as one term**:

```
term = parse (prefix-to-post ^ post-block)
body = strip outer foralls term
conjs = top-level conjuncts of body
```

It then requires exactly one `(!v. POST v <=> …)` conjunct whose LHS is the
statement's `POST` applied to its own bound variable, requires that variable
to be `s'`, requires exactly one `(!s. PRE s <=> …)` conjunct, and requires the
statement to declare `(POST:x86state->bool)`. The instantiated body is the RHS
of that conjunct, so it cannot come from a text slice taken anywhere else.
`--selftest-interpretation` demonstrates the refusals:

```
PARSEPOST_LHS_DEMO refused :: parse_post: expected exactly one (!s'. POST s' <=> ...) conjunct, found 0
PARSEPOST_BINDER_DEMO refused :: parse_post: no `(!s'. POST s' <=> ...)` conjunct in the statement
```

(The first renames the post conjunct's LHS to `PRE`; the second renames its
binder to `t`. Both statements still parse. `parse_post` refuses both.)

## 5. Precondition evaluation (gap 4)

The outer premise conjuncts are split structurally from the same parsed body.
A premise whose syntax is arithmetic — numerals, `pc`, `sadr`, `yv`, `Z`, `X`,
`zi`/`xi` applied to a bound index, `+ - * EXP`, `< <= =`, `/\ ==> \/`, and the
integer injection/negation `&`, `--` (parsed here as `real_of_num`,
`real_neg`, `real_add`, `real_sub`, `real_le`, `real_lt`) — is evaluated
against the concrete scalar state. Every other premise is recorded as
`uninterpreted`, never dropped, and named in the verdict.

For r2 (`--dump`; `:?NNNN` type annotations elided for readability, the
classifications and order are verbatim):

```
PRE_CENSUS arithmetic=7 uninterpreted=6 [nonoverlapping x6]
PRE_ITEM 0 arithmetic :: pc < 2 EXP 64
PRE_ITEM 1 arithmetic :: sadr < 2 EXP 64
PRE_ITEM 2 arithmetic :: yv < 2 EXP 64
PRE_ITEM 3 arithmetic :: -- &(2 EXP 31) <= &sadr - (&pc + &7)
PRE_ITEM 4 arithmetic :: &sadr - (&pc + &7) < &(2 EXP 31)
PRE_ITEM 5 arithmetic :: forall i. i < 16 ==> zi i < 2 EXP 64
PRE_ITEM 6 arithmetic :: forall i. i < 16 ==> xi i < 2 EXP 64
PRE_ITEM 7 uninterpreted :: (z = x \/ nonoverlapping (z,8 * 16) (x,8 * 16))
PRE_ITEM 8 uninterpreted :: nonoverlapping (word pc,902) (z,8 * 16)
PRE_ITEM 9 uninterpreted :: nonoverlapping (word pc,902) (x,8 * 16)
PRE_ITEM 10 uninterpreted :: nonoverlapping (word pc,902) (stk,40)
PRE_ITEM 11 uninterpreted :: nonoverlapping (stk,40) (z,8 * 16)
PRE_ITEM 12 uninterpreted :: nonoverlapping (stk,40) (x,8 * 16)
```

All seven arithmetic premises hold for every vector; the six nonoverlapping
premises are recorded as `uninterpreted` and appear in every per-vector line
and in the statement verdict:

```
VEC V0_falsifier = witness_satisfies  [z=0, x_0..15=0, x_16=1, y=1] (arithmetic=7/7 uninterpreted=6 [nonoverlapping x6])
…
VERDICT …/go-addmulvvw-statement-r2.txt = ACCEPT (premises: arithmetic=7/7 uninterpreted=6 [nonoverlapping x6])
```

The superseded statement has five nonoverlapping premises and five arithmetic
ones; all five arithmetic premises hold, and V0 is still refuted:

```
VERDICT …/go-addmulvvw-statement.txt = REJECT (premises: arithmetic=5/5 uninterpreted=5 [nonoverlapping x5])
```

A false arithmetic premise is reported as `concrete_refutes` with the premise
named in the residue. Acceptance is therefore explicitly conditional on the
six `uninterpreted` nonoverlapping premises, which are named, not dropped.

## 6. Verdict taxonomy (gap 5)

Per vector:

- `witness_satisfies` — the concrete instance satisfies the property.
- `concrete_refutes` — a concrete instance falsifies a necessary property
  (a non-existential conjunct, or an arithmetic premise).
- `witness_failed_unresolved` — the vector's proposed witness for `?cc` fails
  the existential body, so existential validity is unresolved. Another witness
  may exist; this is **never** reported as `concrete_refutes`.
- `unsupported` — the evaluator refuses or cannot interpret the term.

The postcondition is split into its top-level conjuncts before evaluation.
Each conjunct is evaluated separately; the last one is the `?cc. …`
existential. A false ground term in a non-existential conjunct is
`concrete_refutes`; a false ground term in the existential conjunct is
`witness_failed_unresolved`. The rank is
`concrete_refutes` > `unsupported` > `witness_failed_unresolved` >
`witness_satisfies`.

M8 (`cc 0 = 0` → `cc 0 = 1`) is the existential control. Every vector's
witness has `cc 0 = 0`, so every witness fails; no vector reports a
refutation:

```
M8 V0_falsifier=W V1_zero=W V2_single=W V3_max=W V4_carry=W V5_beyond16=W real=NOT-ACCEPTED
TAXONOMY M8 V0_falsifier = witness_failed_unresolved :: 0 = 1
TAXONOMY M8 V1_zero = witness_failed_unresolved :: 0 = 1
TAXONOMY M8 V2_single = witness_failed_unresolved :: 0 = 1
TAXONOMY M8 V3_max = witness_failed_unresolved :: 0 = 1
TAXONOMY M8 V4_carry = witness_failed_unresolved :: 0 = 1
TAXONOMY M8 V5_beyond16 = witness_failed_unresolved :: 0 = 1
```

## 7. Mutation table (`--mutate`)

`tools/run_go_addmulvvw_concrete_gate.sh --mutate` (r2, six vectors, nine
mutants). `A` = `witness_satisfies`, `R` = `concrete_refutes`,
`W` = `witness_failed_unresolved`, `X` = `unsupported`.

```
MUTROW M1 V0_falsifier=A V1_zero=A V2_single=A V3_max=R V4_carry=R V5_beyond16=A real=REJECT => REJECTED
MUTROW M2 V0_falsifier=A V1_zero=A V2_single=A V3_max=A V4_carry=A V5_beyond16=R real=REJECT => REJECTED
MUTROW M3 V0_falsifier=A V1_zero=A V2_single=A V3_max=A V4_carry=A V5_beyond16=R real=REJECT => REJECTED
MUTROW M4 V0_falsifier=A V1_zero=A V2_single=A V3_max=W V4_carry=W V5_beyond16=A real=UNRESOLVED => witness_failed_unresolved
MUTROW M5 V0_falsifier=A V1_zero=A V2_single=A V3_max=A V4_carry=A V5_beyond16=A real=ACCEPT => EQUIVALENT(M5_EQUIVALENCE)
MUTROW M6 V0_falsifier=A V1_zero=A V2_single=R V3_max=R V4_carry=R V5_beyond16=R real=REJECT => REJECTED
MUTROW M7 V0_falsifier=X V1_zero=X V2_single=X V3_max=X V4_carry=X V5_beyond16=X real=REFUSED => REJECTED(unsupported)
MUTROW M8 V0_falsifier=W V1_zero=W V2_single=W V3_max=W V4_carry=W V5_beyond16=W real=UNRESOLVED => witness_failed_unresolved
MUTROW M9 V0_falsifier=X V1_zero=X V2_single=X V3_max=X V4_carry=X V5_beyond16=X real=REFUSED => REJECTED(unsupported)
MUTATE_RESULT: no defective survivors (9 mutants; 4 refuted, 2 unsupported, 2 witness_failed_unresolved, 1 equivalent)
=== MUTATION_GATE_OK ===
```

M7, M8 and M9 all parse. None is unparseable, and none is classified
`UNPARSEABLE`; the stop-condition case does not arise. M7 and M9 are
deliberate per-vector refusals (`unsupported`) by the state key and by
`atom_val`, not failures to parse.

### M1–M6: unchanged mutant files and acceptance decisions

`research/specs/mutants/M1.txt … M6.txt` are byte-identical to XCII.368 (the
generator and the six mutation needles are unchanged; `git status` lists only
`M7.txt`, `M8.txt`, `M9.txt` as new). The acceptance decisions are unchanged:
M1 is still refuted at V3/V4, M2 and M3 at V5, M6 at V2–V5; M5 is still
`EQUIVALENT(M5_EQUIVALENCE)`, and `--selftest-m5-variant` still reports

```
MUTROW M5 V0_falsifier=A V1_zero=A V2_single=A V3_max=A V4_carry=A V5_beyond16=A real=ACCEPT => EQUIVALENT(M5_EQUIVALENCE)
MUTROW M5_window14 V0_falsifier=A V1_zero=A V2_single=A V3_max=A V4_carry=A V5_beyond16=A real=ACCEPT => SURVIVOR (unproved equivalence)
=== M5_VARIANT_OK ===
```

One per-vector **label** moves: M4 at V3/V4 was `R` in XCII.368 and is `W`
here. That is required by the taxonomy of §6: M4's sign flip is inside the
`?cc` body, so the vector's witness fails while the existential remains
unresolved. Reporting it as `concrete_refutes` would violate the rule that a
failed existential witness is never a refutation. M4 is still not accepted by
the gate (unchanged decision); only its honest class name changed.

## 8. `--selftest`: old REJECT, r2 ACCEPT

```
GATE statement=…/go-addmulvvw-statement.txt path=real-term mode=state-aware
VEC V0_falsifier = concrete_refutes  [z=0, x_0..15=0, x_16=1, y=1]
  RESIDUE 0 + 2 EXP (64 * 16) * 0 =
VEC V1_zero = witness_satisfies  [z=0, x=0, y=0] (arithmetic=5/5 uninterpreted=5 [nonoverlapping x5])
VEC V2_single = witness_satisfies  [z_0=3, x_0=2, y=5] (arithmetic=5/5 uninterpreted=5 [nonoverlapping x5])
VEC V3_max = witness_satisfies  [z_i=x_i=2^64-1 for i<16, y=2^64-1] (arithmetic=5/5 uninterpreted=5 [nonoverlapping x5])
VEC V4_carry = witness_satisfies  [z_i=1, x_i=2^64-1 for i<16, y=2^64-1] (arithmetic=5/5 uninterpreted=5 [nonoverlapping x5])
VEC V5_beyond16 = witness_satisfies  [z_0=3, x_0=2, y=5, z_16=7 (pre-destination limb beyond the window)] (arithmetic=5/5 uninterpreted=5 [nonoverlapping x5])
VERDICT …/go-addmulvvw-statement.txt = REJECT (premises: arithmetic=5/5 uninterpreted=5 [nonoverlapping x5])
GATE statement=…/go-addmulvvw-statement-r2.txt path=real-term mode=state-aware
VEC V0_falsifier = witness_satisfies  [z=0, x_0..15=0, x_16=1, y=1] (arithmetic=7/7 uninterpreted=6 [nonoverlapping x6])
VEC V1_zero = witness_satisfies  [z=0, x=0, y=0] (arithmetic=7/7 uninterpreted=6 [nonoverlapping x6])
VEC V2_single = witness_satisfies  [z_0=3, x_0=2, y=5] (arithmetic=7/7 uninterpreted=6 [nonoverlapping x6])
VEC V3_max = witness_satisfies  [z_i=x_i=2^64-1 for i<16, y=2^64-1] (arithmetic=7/7 uninterpreted=6 [nonoverlapping x6])
VEC V4_carry = witness_satisfies  [z_i=1, x_i=2^64-1 for i<16, y=2^64-1] (arithmetic=7/7 uninterpreted=6 [nonoverlapping x6])
VEC V5_beyond16 = witness_satisfies  [z_0=3, x_0=2, y=5, z_16=7 (pre-destination limb beyond the window)] (arithmetic=7/7 uninterpreted=6 [nonoverlapping x6])
VERDICT …/go-addmulvvw-statement-r2.txt = ACCEPT (premises: arithmetic=7/7 uninterpreted=6 [nonoverlapping x6])
=== SELFTEST old=REJECT new=ACCEPT falsifier=V0_falsifier ===
=== CONCRETE_GATE_OK ===
```

The old statement's residue is the same false total equation as before:
`bignum(z,128)s' + 2^1024·0 = 0` versus `Z + X·yv = 0 + 2^1024·1`.

## 9. Reproducibility

Frozen digests, before the work and after it (unchanged):

```
before: bd9cb0b79aec20de16ca119a1cbdf06fc7ec92578a7116c7dcad75f463e8730f  research/specs/go-addmulvvw-statement-r2.txt
after:  bd9cb0b79aec20de16ca119a1cbdf06fc7ec92578a7116c7dcad75f463e8730f  research/specs/go-addmulvvw-statement-r2.txt
        9bb06238e5693ef1ea60036a76b95cf67fab46bf9df914277f1072403444121e  research/specs/go-addmulvvw-statement.txt
```

`free -g` before the runs (the 12G cap is below one third of available):

```
               total        used        free      shared  buff/cache   available
Mem:             125          29          87           0           9          96
Swap:            125          45          80
```

`tools/cap.sh` summary lines (runner, one process at a time):

```
mutate              cap.sh: group=2978357 rc=0 sampled_group_peak_rss_kb=69940 max_process_vmhwm_kb=69940
selftest            cap.sh: group=2979403 rc=0 sampled_group_peak_rss_kb=68716 max_process_vmhwm_kb=68716
selftest-interp     cap.sh: group=2976241 rc=0 sampled_group_peak_rss_kb=68672 max_process_vmhwm_kb=68672
```

Rust regression suite (nothing under `src/**` was changed):

```
$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 792 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s
cap.sh: group=2977328 rc=0 sampled_group_peak_rss_kb=41252 max_process_vmhwm_kb=80744
```

## 10. Files

- `tools/go_addmulvvw_concrete_gate.ml` — state-keyed structural rewrite,
  strict `atom_val`, validated `parse_post`, arithmetic-premise evaluation,
  the four-way per-vector taxonomy, and `--selftest-interpretation`.
- `tools/run_go_addmulvvw_concrete_gate.sh` — passes
  `--selftest-interpretation` through and prints the new
  `PRE_ITEM`/`TAXONOMY`/demonstration lines; still under `tools/cap.sh 12G`.
- `research/specs/mutants/M7.txt`, `M8.txt`, `M9.txt` — new deterministic
  mutants. `M1.txt … M6.txt` are unchanged.
- `TODO.md` — T11.65.8.
- This receipt.
