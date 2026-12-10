# XCII.408 — gate truth: vacuity, whole-statement evaluation, path partition (T11.68.1–3)

- **Date:** 2026-12-10
- **Tool:** `tools/go_addmulvvw_concrete_gate.ml`, run only through
  `tools/run_go_addmulvvw_concrete_gate.sh` (`tools/cap.sh 12G`, one process at a time).
- **Statements under test:** `research/specs/go-addmulvvw-statement-r2.txt` (bare universal
  conjunction — the r2 form) and `research/specs/go-addmulvvw-statement-r3.txt` (`A ==> C`).
  Both files were read-only for this task; their digests are unchanged (below).

Free memory before the runs, as required by the resource rules:

```
               total        used        free      shared  buff/cache   available
Mem:             125          67          17           0          40          57
```

Every run printed a cap line; the largest single-run peak was:

```
cap.sh: group=412138 rc=0 sampled_group_peak_rss_kb=74420 max_process_vmhwm_kb=74420
```

No cap fired, no OOM.

## 1. Five-way taxonomy (T11.68.1)

`eval_prepared` is replaced by `eval_instance form`, where `form` is read from the statement's
own top level (`imp` iff there is exactly one `==>` at parenthesis depth 0 after the binders;
`conj` otherwise). The class of a concrete instance is one of:

| class | meaning |
|---|---|
| `witness_satisfies` | all premises hold and the conclusion holds for this input |
| `concrete_refutes` | all premises hold and the conclusion is false |
| `input_inadmissible` | a premise fails, for an implication (the input is outside the contract's domain) |
| `vacuous_contract` | no input can satisfy the premises (specification-quality refusal) |
| `proved` | reserved for a kernel-checked statement; never inferred from a test |

A failed premise is no longer unconditionally a refutation. For `form = conj` (a bare
conjunction) a failed premise is still `concrete_refutes`, because the statement asserts the
premise as a conjunct. Vacuity is detected by an unsatisfiable arithmetic premise: `t < 0`
where `t : num`. The unsatisfiability is kernel-backed with `ARITH_RULE`
(`!pc:num. ~(pc < 0)`, `hyps=0`); when no small kernel fact is available the detail says
`argument` instead.

Reclassification:

```
MUTROW M12 struct=OK V0_falsifier=V V1_zero=V V2_single=V V3_max=V V4_carry=V V5_beyond16=V real=VACUOUS => REFUSED(vacuous)
VACUOUS_CONTRACT M12 V0_falsifier :: premise: pc < 0 :: premise `pc < 0` is false for every natural (`pc < 0`) [kernel: ARITH_RULE proved forall pc. ~(pc < 0) (hyps=0)]
```

M4 and M8 are unchanged (`REJECTED` by `concrete_refutes`); M5 is unchanged
(`EQUIVALENT(M5_EQUIVALENCE)`). The complete table:

```
MUTROW M1 struct=OK V0_falsifier=A V1_zero=A V2_single=A V3_max=R V4_carry=R V5_beyond16=A real=REJECT => REJECTED
MUTROW M2 struct=OK V0_falsifier=A V1_zero=A V2_single=A V3_max=A V4_carry=A V5_beyond16=R real=REJECT => REJECTED
MUTROW M3 struct=OK V0_falsifier=A V1_zero=A V2_single=A V3_max=A V4_carry=A V5_beyond16=R real=REJECT => REJECTED
MUTROW M4 struct=OK V0_falsifier=A V1_zero=A V2_single=A V3_max=R V4_carry=R V5_beyond16=A real=REJECT => REJECTED
MUTROW M5 struct=OK V0_falsifier=A V1_zero=A V2_single=A V3_max=A V4_carry=A V5_beyond16=A real=ACCEPT => EQUIVALENT(M5_EQUIVALENCE)
MUTROW M6 struct=OK V0_falsifier=A V1_zero=A V2_single=R V3_max=R V4_carry=R V5_beyond16=R real=REJECT => REJECTED
MUTROW M7 struct=OK V0_falsifier=X V1_zero=X V2_single=X V3_max=X V4_carry=X V5_beyond16=X real=REFUSED => REJECTED(unsupported)
MUTROW M8 struct=OK V0_falsifier=R V1_zero=R V2_single=R V3_max=R V4_carry=R V5_beyond16=R real=REJECT => REJECTED
MUTROW M9 struct=OK V0_falsifier=X V1_zero=X V2_single=X V3_max=X V4_carry=X V5_beyond16=X real=REFUSED => REJECTED(unsupported)
MUTROW M10 struct=REFUSED real=NOT_RUN => REJECTED(structure) :: missing implication: the top-level body is a bare universal conjunction, not `A ==> C`
MUTROW M11 struct=OK V0_falsifier=R V1_zero=R V2_single=R V3_max=R V4_carry=R V5_beyond16=R real=REJECT => REJECTED
MUTROW M12 struct=OK V0_falsifier=V V1_zero=V V2_single=V V3_max=V V4_carry=V V5_beyond16=V real=VACUOUS => REFUSED(vacuous)
MUTROW M13 struct=REFUSED real=NOT_RUN => REJECTED(structure) :: the consequent has 1 `ensures x86` clauses; the frozen statement has two dispatch clauses (ADX and generic), so one execution path is not represented
MUTROW M14 struct=REFUSED real=NOT_RUN => REJECTED(structure) :: duplicated dispatch clause: both `ensures` guards are the same predicate, so the generic (non-ADX) path is not represented
MUTROW M15 struct=REFUSED real=NOT_RUN => REJECTED(structure) :: the generic (non-ADX) path admits no legitimate initial state: its guard is unsatisfiable on the state model
MUTATE_RESULT: no survivors (15 mutants; 7 refuted, 4 structure-refused, 1 vacuous, 0 inadmissible, 2 unsupported, 1 equivalent, 0 survivors, 0 unresolved, 0 unparseable)
```

`--mutate` kills a mutant only on `concrete_refutes` or a structure refusal. `vacuous_contract`
is counted and reported as its own category (`REFUSED(vacuous)`, with `VACUOUS_CONTRACT`
lines), never as a kill and never as a survivor.

## 2. Whole-statement evaluation (T11.68.2)

The whole statement is evaluated with every bound variable instantiated. The instance set is
each of the six vectors crossed with `pc = sadr ∈ {0, 2^64−1, 2^64}` (a boundary `pc` needs a
`sadr` in the contract's ±2^31 window; `sadr = pc` keeps the relative-range premise true at
`0` and `2^64−1`), plus the aliasing case `z = x` at `pc = 0` (same address, source limbs equal
to destination limbs). All premises are evaluated on the model, including `nonoverlapping` and
the `z = x ∨ ...` disjunction; the postcondition is decided by the existing forced-recurrence
procedure. The top-level connective is then classified by the taxonomy in §1.

Command: `tools/run_go_addmulvvw_concrete_gate.sh --whole-check FILE`.

r2 (bare conjunction) — false at `pc = 2^64` because the statement asserts `pc < 2 EXP 64` as a
conjunct:

```
WHOLE_TABLE .../go-addmulvvw-statement-r2.txt witness_satisfies=18 concrete_refutes=6 input_inadmissible=0 vacuous_contract=0 witness_failed_unresolved=0 unsupported=0
WHOLE_VERDICT .../go-addmulvvw-statement-r2.txt = OK
```

The six refutations are the `pc=2^64` rows; e.g.

```
WHOLE .../go-addmulvvw-statement-r2.txt V0_falsifier pc=2^64 => concrete_refutes :: premise (asserted conjunct): pc < 2 EXP 64
```

r3 (implication) — `pc = 2^64` is inadmissible, and every admissible instance satisfies:

```
WHOLE_TABLE .../go-addmulvvw-statement-r3.txt witness_satisfies=18 concrete_refutes=0 input_inadmissible=6 vacuous_contract=0 witness_failed_unresolved=0 unsupported=0
WHOLE_VERDICT .../go-addmulvvw-statement-r3.txt = OK
WHOLE .../go-addmulvvw-statement-r3.txt V0_falsifier pc=2^64 => input_inadmissible :: premise: pc < 2 EXP 64
```

The aliasing rows (`z = x`) are all `witness_satisfies` for r3. Scope note: the
`ensures ... MAYCHANGE` frame cannot be parsed in the stripped kernel (`MAYCHANGE cannot have
type ...`), so the proposition evaluated here is the statement's own premise conjunction and
its own POST guarantee; the two dispatch clauses are checked separately in §3.

## 3. Path partition (T11.68.3)

The structure gate now requires exactly two `ensures x86` dispatch clauses, verifies that both
guards share the `PRE s` precondiction (checked on the statement's own text, not
reconstructed), and evaluates the guards on the concrete state model: `PRE s` is the model
boolean true for the domain, and `read (memory :> bytes8 (word sadr)) s` ranges over
`{0,1,2,255}`. It then requires both paths to admit an initial state, mutual exclusion, and
exhaustiveness over the `PRE`-satisfying domain. (Both clauses conjoin `PRE`, so their union is
`PRE`; `∀s` exhaustiveness is therefore stated over the contract domain. The guard residuals
themselves, `g` and `¬g`, are exhaustive for every `s`.)

r3 accepted:

```
STRUCTURE_TOPLEVEL .../go-addmulvvw-statement-r3.txt : !vars. A ==> C, 13 binders; A = 15 conjuncts (13 premises + 2 definitions); C = 2 `ensures x86` clauses
PATH_PARTITION .../go-addmulvvw-statement-r3.txt :: exhaustive=yes exclusive=yes adx_state=yes generic_state=yes shared_pre=s model=byte{0,1,2,255}
STRUCTURE_ACCEPT .../go-addmulvvw-statement-r3.txt
```

r2 still refused by the structure gate:

```
STRUCTURE_REFUSAL .../go-addmulvvw-statement-r2.txt :: missing implication: the top-level body is a bare universal conjunction, not `A ==> C`
STRUCTURE_REJECT .../go-addmulvvw-statement-r2.txt
```

M13–M15 are each refused with a named reason (see the MUTROW lines in §1): one clause (generic
path missing), duplicated clause (both guards test the ADX dispatch), and an unsatisfiable
generic guard (the path admits no legitimate initial state). No survivors.

## 4. Controls re-run

```
=== SELFTEST old=REJECT new=ACCEPT falsifier=V0_falsifier whole_old=OK whole_new=OK ===
=== CONCRETE_GATE_OK ===
```

`--freeze-check` on r3: `PASS` (structure + real-term + whole-statement all agree).
`--selftest-interpretation`: `=== INTERPRETATION_GATE_OK ===` (M7 state keying, M8
`concrete_refutes`, M9 strict read, parse_post all unchanged).
`--selftest-m5-variant`: `MUTROW M5 ... => EQUIVALENT(M5_EQUIVALENCE)` and the window-14
variant remains `SURVIVOR (unproved equivalence)`; `=== M5_VARIANT_OK ===`.

## 5. Statement digests (unchanged before and after)

```
bd9cb0b79aec20de16ca119a1cbdf06fc7ec92578a7116c7dcad75f463e8730f  research/specs/go-addmulvvw-statement-r2.txt
32ba37264840e9664f0511c6c0a3276ea029ce0a1faad877ba05fbdc26435262  research/specs/go-addmulvvw-statement-r3.txt
```

## 6. Honest limits

- The `MAYCHANGE` frame and the `ensures` typing are not modelled (T11.68.4); the POST
  guarantee they carry is.
- `nonoverlapping` is evaluated as non-wrapping byte-interval disjointness on the fixed
  addresses. At `pc = 2^64` the statement is already inadmissible/refuted on `pc < 2^64`, so the
  wrap question does not affect any classification here.
- The whole-statement tables cover `pc = sadr` boundary values and the `z = x` aliasing case;
  they are not an exhaustive exploration of the input space. A `witness_satisfies` is a
  witness; only `concrete_refutes` refutes.
