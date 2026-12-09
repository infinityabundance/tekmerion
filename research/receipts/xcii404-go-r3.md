# XCII.404 — T11.66.1: r2 is false as written; r3 supersedes it and the structure gate refuses r2

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (based on `15bdfcd`).
- **Task:** T11.66.1 (P0). The Go `addMulVVW1024` statement `r2` is a bare universal
  conjunction with no implication. Issue `r3`, preserve `r2`, add a top-level
  structure gate and mutants M10–M12, and refuse `r2` by name with a witness.
- **Result in one line:** `r3` is `!vars. A ==> C`, accepted by the structure,
  concrete and mutation gates; `r2` is refused by the structure gate with the
  `pc = 2^64` witness; all twelve mutants are rejected or proof-backed equivalent,
  with zero survivors.

The containing commit is found with
`git log -- research/receipts/xcii404-go-r3.md`.

## 1. The defect

`research/specs/go-addmulvvw-statement-r2.txt` (sha256
`bd9cb0b79aec20de16ca119a1cbdf06fc7ec92578a7116c7dcad75f463e8730f`, unchanged by
this task) has the top-level form

```text
!z x yv pc sadr stk ra X Z (zi) (xi) (PRE) (POST).
    <premise conjunction> /\
    ensures x86 ... /\ ensures x86 ...
```

The top level is a **conjunction**, not an implication. A universal conjunction
asserts every conjunct, so it asserts the premise `pc < 2 EXP 64` for every
`pc`. The counterexample is

```text
pc = 2 EXP 64
```

Then `pc < 2 EXP 64` is false, so the universally quantified conjunction is
false. No sound constructor can prove `r2`, and the concrete gate missed it
because it only evaluates instances of the postcondition.

**`r2` is superseded and must not be used for proof construction.** It is
preserved byte-for-byte for history. This note does not rewrite any earlier
receipt; receipts that quote `r2` as the current statement (among them
`xcii364`, `xcii365`, `xcii368`, `xcii369`, `xcii371`, `xcii372`, `xcii373`,
`xcii385`, `xcii386`, `xcii388`) now refer to a superseded statement, and this
receipt is the correction.

## 2. r3

`research/specs/go-addmulvvw-statement-r3.txt` is `r2` with exactly two changes:
` /\` before the first `ensures` becomes ` ==>` (relying on `==>` binding
weaker than `/\`), and the two `ensures` clauses are grouped with parentheses.
The `PRE`/`POST` structure and all arithmetic are unchanged. Its top-level form
is

```text
!z x yv pc sadr stk ra X Z (zi:num->num) (xi:num->num)
   (PRE:x86state->bool) (POST:x86state->bool).
    (<13 premise conjuncts> /\ (!s. PRE s <=> ...) /\ (!s'. POST s' <=> ...))
    ==>
    (ensures x86 (\s. PRE s /\ read (memory :> bytes8 (word sadr)) s = word 1:byte)
                 POST <frame>
     /\ ensures x86 (\s. PRE s /\ ~(read (memory :> bytes8 (word sadr)) s = word 1:byte))
                 POST <frame>)
```

Digests:

```text
r2  bd9cb0b79aec20de16ca119a1cbdf06fc7ec92578a7116c7dcad75f463e8730f  (unchanged, 11227 bytes)
r3  32ba37264840e9664f0511c6c0a3276ea029ce0a1faad877ba05fbdc26435262  (11230 bytes)
ots e62b541ea5aeba2a57769264762cf93b3ab5522cea1815fa0209986d9ced2161  (840 bytes)
```

The mutant `M10` (missing implication) is byte-identical to `r2`:

```text
bd9cb0b79aec20de16ca119a1cbdf06fc7ec92578a7116c7dcad75f463e8730f  research/specs/mutants/M10.txt
bd9cb0b79aec20de16ca119a1cbdf06fc7ec92578a7116c7dcad75f463e8730f  research/specs/go-addmulvvw-statement-r2.txt
```

## 3. The structure gate

`tools/go_addmulvvw_concrete_gate.ml` gains `--structure-check FILE` and the
freeze path now calls it first (`--freeze-check` fails closed on a structure
refusal). The check:

1. strips the enclosing backticks and locates the binder dot;
2. requires exactly one `==>` at parenthesis depth zero (a bare conjunction, or
   more than one top-level implication, is refused);
3. parses the antecedent with HOL Light, strips its quantifiers, and requires a
   conjunction with exactly one `PRE` definition, exactly one `POST` definition
   and at least one further premise;
4. splits the consequent at top-level `/\` and requires every conjunct to begin
   `ensures x86`; no `ensures` may occur in the antecedent.

The consequent is validated syntactically rather than parsed: the bare stamped
kernel has no s2n-bignum `MAYCHANGE`, and `parse_term` on a full `ensures`
clause fails with `MAYCHANGE cannot have type (_)list->...` (verified with a
probe under `.bench/probe/`). The antecedent is parsed with the same HOL parser
the concrete gate already uses.

### r3 (ACCEPT)

```text
=== go_addmulvvw top-level structure gate (T11.66.1) ===
STRUCTURE_TOPLEVEL /mnt/1tb_kingston/Tekmerion/research/specs/go-addmulvvw-statement-r3.txt : !vars. A ==> C, 13 binders; A = 15 conjuncts (13 premises + 2 definitions); C = 2 `ensures x86` clauses
STRUCTURE_ACCEPT /mnt/1tb_kingston/Tekmerion/research/specs/go-addmulvvw-statement-r3.txt
=== replay exit rc=0 ===
```

### r2 (REFUSE, with witness)

```text
=== go_addmulvvw top-level structure gate (T11.66.1) ===
STRUCTURE_REFUSAL /mnt/1tb_kingston/Tekmerion/research/specs/go-addmulvvw-statement-r2.txt :: missing implication: the top-level body is a bare universal conjunction, not `A ==> C`
STRUCTURE_WITNESS /mnt/1tb_kingston/Tekmerion/research/specs/go-addmulvvw-statement-r2.txt :: `pc = 2 EXP 64` makes the conjunct `pc < 2 EXP 64` false, so the universal conjunction is false; this is the r2 form, superseded by r3
STRUCTURE_REJECT /mnt/1tb_kingston/Tekmerion/research/specs/go-addmulvvw-statement-r2.txt
=== replay exit rc=1 ===
```

`--freeze-check r2` therefore stops at

```text
=== FREEZE-CHECK /mnt/1tb_kingston/Tekmerion/research/specs/go-addmulvvw-statement-r2.txt = FAIL (structure) ===
```

## 4. Concrete freeze of r3

```text
GATE statement=.../go-addmulvvw-statement-r3.txt path=real-term mode=state-aware
VEC V0_falsifier = witness_satisfies  [z=0, x_0..15=0, x_16=1, y=1] (arithmetic=7/7 uninterpreted=6 [nonoverlapping x6])
VEC V1_zero = witness_satisfies  [z=0, x=0, y=0] (arithmetic=7/7 uninterpreted=6 [nonoverlapping x6])
VEC V2_single = witness_satisfies  [z_0=3, x_0=2, y=5] (arithmetic=7/7 uninterpreted=6 [nonoverlapping x6])
VEC V3_max = witness_satisfies  [z_i=x_i=2^64-1 for i<16, y=2^64-1] (arithmetic=7/7 uninterpreted=6 [nonoverlapping x6])
VEC V4_carry = witness_satisfies  [z_i=1, x_i=2^64-1 for i<16, y=2^64-1] (arithmetic=7/7 uninterpreted=6 [nonoverlapping x6])
VEC V5_beyond16 = witness_satisfies  [z_0=3, x_0=2, y=5, z_16=7 (pre-destination limb beyond the window)] (arithmetic=7/7 uninterpreted=6 [nonoverlapping x6])
VERDICT .../go-addmulvvw-statement-r3.txt = ACCEPT (premises: arithmetic=7/7 uninterpreted=6 [nonoverlapping x6])
=== FREEZE-CHECK .../go-addmulvvw-statement-r3.txt = PASS ===
=== replay exit rc=0 ===
```

`--selftest` (historical statement vs r3) reports
`old=REJECT new=ACCEPT falsifier=V0_falsifier` and `CONCRETE_GATE_OK`.
`--selftest-m5-variant` reports `M5_VARIANT_OK`, and
`--selftest-interpretation` reports `INTERPRETATION_GATE_OK`.

## 5. Mutation table (base r3)

`--mutate` writes each mutant to `research/specs/mutants/` and runs the
structure check first, then the concrete vectors. M1–M9 and M11 are post-block
substitutions; M10 and M12 are whole-text structural controls.

```text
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
MUTROW M12 struct=OK V0_falsifier=R V1_zero=R V2_single=R V3_max=R V4_carry=R V5_beyond16=R real=REJECT => REJECTED
MUTATE_RESULT: no survivors (12 mutants; 8 refuted, 1 structure-refused, 2 unsupported, 1 equivalent, 0 survivors, 0 unresolved, 0 unparseable)
=== MUTATION_GATE_OK ===
```

The three new controls:

| Mutant | Change | Refused by | Named reason |
|---|---|---|---|
| **M10** | replace the top-level `==>` with `/\` (byte-identical to `r2`) | structure gate | `missing implication: the top-level body is a bare universal conjunction, not A ==> C`; witness `pc = 2 EXP 64` |
| **M11** | postcondition polarity `0 <= val (...) s'` → `val (...) s' < 0` | concrete gate (all six vectors `concrete_refutes`) | the postcondition is false: a natural-number `val(...)` is never `< 0` |
| **M12** | premise `pc < 2 EXP 64` → `pc < 0` | concrete gate (all six vectors `concrete_refutes`) | `premise: pc < 0` — no natural number satisfies the antecedent |

M4 (`REJECTED`), M5 (`EQUIVALENT(M5_EQUIVALENCE)`) and M8 (`REJECTED`,
`concrete_refutes`) keep their previous classifications. M7 and M9 are still
refused by the state key and the strict read structure, respectively; their
`TAXONOMY` reasons are in the full log.

## 6. OpenTimestamps

```console
$ .bench/ots-venv/bin/ots stamp research/specs/go-addmulvvw-statement-r3.txt
Submitting to remote calendar https://a.pool.opentimestamps.org
Submitting to remote calendar https://b.pool.opentimestamps.org
Submitting to remote calendar https://a.pool.eternitywall.com
Submitting to remote calendar https://ots.btc.catallaxy.com
```

`ots info` shows four **pending** attestations; `ots verify` reports:

```text
Calendar https://bob.btc.calendar.opentimestamps.org: Pending confirmation in Bitcoin blockchain
Calendar https://finney.calendar.eternitywall.com: Pending confirmation in Bitcoin blockchain
Calendar https://btc.calendar.catallaxy.com: Pending confirmation in Bitcoin blockchain
Calendar https://alice.btc.calendar.opentimestamps.org: Pending confirmation in Bitcoin blockchain
```

This timestamp is **calendar-only (pending Bitcoin attestation)**. It is not
Bitcoin-attested, and this receipt claims no more than the lines above show. The
`.ots` file (`e62b541e...`, 840 bytes) is committed beside `r3`.

## 7. Other checks

```console
$ python3 tools/go_addmulvvw_dims_check.py
== corrected revision: research/specs/go-addmulvvw-statement-r3.txt ==
  bignum_from_memory: 3 reads, z=2 x=1, each 16 limbs (limb slot)
  MAYCHANGE bignum(z, ...): 2 entries, each 16 limbs (limb slot)
  nonoverlapping: 6 pair(s), z/x=128 bytes, pc=902 bytes, stk=40 bytes
  per-limb indices i < 16; carry weight 2 EXP (64 * 16) = 2^1024
PASS: ... the historical revision and every bytes/limbs swap are refused
```

The dimensional checker now reads `r3` as its GOOD input; `r2` is preserved and
is no longer the current statement.

## 8. Files

- New: `research/specs/go-addmulvvw-statement-r3.txt`,
  `research/specs/go-addmulvvw-statement-r3.txt.ots`,
  `research/specs/mutants/M10.txt`, `M11.txt`, `M12.txt`, this receipt.
- Changed: `tools/go_addmulvvw_concrete_gate.ml`,
  `tools/run_go_addmulvvw_concrete_gate.sh`,
  `tools/go_addmulvvw_dims_check.py`, `research/specs/mutants/M1.txt`–`M9.txt`
  (regenerated on the r3 base), `TODO.md` (T11.66.1),
  `research/CLAIMS.md` (append-only statement correction).
- Untouched: `research/specs/go-addmulvvw-statement-r2.txt`,
  `research/specs/go-addmulvvw-statement.txt`, `research/specs/go-holdouts-declaration.md*`,
  `src/**`, `research/sealed/**`, `research/axis-a/**`, `tools/montredc_check.ml`,
  every `proofs/<base>.ml`.

## 9. Reproduction

```console
tools/run_go_addmulvvw_concrete_gate.sh --structure-check research/specs/go-addmulvvw-statement-r3.txt
tools/run_go_addmulvvw_concrete_gate.sh --structure-check research/specs/go-addmulvvw-statement-r2.txt
tools/run_go_addmulvvw_concrete_gate.sh --freeze-check research/specs/go-addmulvvw-statement-r3.txt
tools/run_go_addmulvvw_concrete_gate.sh --freeze-check research/specs/go-addmulvvw-statement-r2.txt
tools/run_go_addmulvvw_concrete_gate.sh --mutate
tools/run_go_addmulvvw_concrete_gate.sh --selftest
python3 tools/go_addmulvvw_dims_check.py
```
