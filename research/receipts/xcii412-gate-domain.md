# XCII.412 — exhaustive dispatch domain, the M16 escape, and the assurance level (T11.69.1–2, gate half of T11.69.6)

- **Date:** 2026-12-10
- **Tool:** `tools/go_addmulvvw_concrete_gate.ml`, run only through
  `tools/run_go_addmulvvw_concrete_gate.sh` (which caps compile/link/run at `tools/cap.sh 12G`,
  one process at a time).
- **Statements under test:** `research/specs/go-addmulvvw-statement-r2.txt` (bare universal
  conjunction) and `research/specs/go-addmulvvw-statement-r3.txt` (`A ==> C`). Both were
  read-only; their digests are unchanged (below).

Free memory before the runs:

```
               total        used        free      shared  buff/cache   available
Mem:             125          14         101           0           9         110
```

Largest single-run cap line:

```
cap.sh: group=21394 rc=0 sampled_group_peak_rss_kb=68140 max_process_vmhwm_kb=68140
```

No cap fired, no OOM.

## 1. Compile gaps finished in the partial edit

The uncommitted working copy did not load. Two errors aborted the camlp5/HOL load, and two
paths were incomplete:

1. `path_partition_check_with` used `parts` after the binding had been deleted. Restored
   `let parts = List.map String.trim (split_top_conj (strip_outer_parens cons_text)) in`
   immediately after the function header.
2. The new header comment line ending `M16 (`P_ADX = (b = 1)`,` had no closing `*)`, so the
   lexer consumed the rest of the file as one comment (`Lexing error: comment not terminated`).
   Added the terminating `*)`.
3. `--selfcheck` and `--selftest-partition-old` were present in the gate but absent from
   `tools/run_go_addmulvvw_concrete_gate.sh`; added both modes (and their output-filter tags).
4. A nested cap: `tools/cap.sh` sets **both** soft and hard `RLIMIT_AS`, so an outer
   `cap.sh 8G -- cargo test` made the driver's inner 12G default unraisable
   (`cap.sh: cannot set RLIMIT_AS to 12582912K; refusing to run uncapped`). The offline test now
   reads the inherited hard limit (`ulimit -Hv`) and passes it as `CAPMEM`, so the gate runs under
   an 8G outer cap without weakening the wrapper.

The `vres` record's new `r_machine : bool option` field is set at its single construction site
(`eval_instance_at`): `None` on the arithmetic-only path, `Some p.pf_ok` on the
whole-statement path.

## 2. Method: exhaustive domain, cheap guard evaluation (T11.69.1)

The dispatch byte `read (memory :> bytes8 (word sadr)) s` is an 8-bit word, so its actual
domain is all 256 values `0..255`, not the four-value sample `{0,1,2,255}` used before. The
partition check now walks `all_byte_values = List.init 256 (fun i -> i)`.

The guards are **parsed once** with HOL Light (`parse_term` on the residual after `PRE s`), and
their boolean structure is then evaluated 256 times by the OCaml `eval_guard` (T/F, `/\`, `\/`,
`~`, `==>`, `=`, and the `PRE s` atom). No HOL reduction is run per value; the 256 evaluations
are pure comparisons on the parsed term and cost no more than the old four-value sample did.
The tested word `word 42:byte` is handled by `guard_num` (the `:byte` annotation is stripped
before parsing, as before).

A sample cannot establish exhaustiveness, so `partition_assurance` caps the sample at L2 and
only the full domain reaches L3. The old sample survives solely as the reproducible M16 control.

## 3. M16: before and after

M16 is `P_ADX(b) = (b = 1)`, `P_generic(b) = (b <> 1 /\ b <> 42)`. It leaves `b = 42`
uncovered but escapes the old sample `{0,1,2,255}`. `--selftest-partition-old` derives M16 from
r3's own consequent and runs both domains:

```
PARTITION_BASELINE_OLD = ACCEPT :: exhaustive=yes exclusive=yes adx_state=yes generic_state=yes shared_pre=s domain=sample{0,1,2,255} (4 values) assurance=L2
PARTITION_BASELINE_NEW = ACCEPT :: exhaustive=yes exclusive=yes adx_state=yes generic_state=yes shared_pre=s domain=byte[0..255] (256 values) assurance=L3
PARTITION_M16_OLD = ACCEPT :: exhaustive=yes exclusive=yes adx_state=yes generic_state=yes shared_pre=s domain=sample{0,1,2,255} (4 values) assurance=L2
PARTITION_M16_NEW = REFUSED :: the dispatch predicates are not exhaustive: no path applies at b = 42 (domain byte[0..255] (256 values))
PARTITION_RESULT: baseline=ACCEPT(both domains) M16_old=SURVIVES(sample cannot see b=42) M16_new=REFUSED(names b=42)
=== PARTITION_SELFTEST_OK ===
```

So the old four-value sample **accepts** M16, and the 256-value domain **refuses** it, naming
`b = 42`. Reproduction:

```
tools/run_go_addmulvvw_concrete_gate.sh --selftest-partition-old \
    research/specs/go-addmulvvw-statement-r3.txt
```

M16 is also a permanent mutant in `--mutate`; being non-exhaustive it is `REJECTED(structure)`:

```
MUTANT M16: non-exhaustive dispatch: generic `~g` weakened to `b <> 1 /\ b <> 42`, leaving b = 42 uncovered
MUTROW M16 struct=REFUSED real=NOT_RUN => REJECTED(structure) [assurance=L0] :: the dispatch predicates are not exhaustive: no path applies at b = 42 (domain byte[0..255] (256 values))
MUTATE_RESULT: no survivors (16 mutants; 7 refuted, 5 structure-refused, 1 vacuous, 0 inadmissible, 2 unsupported, 1 equivalent, 0 survivors, 0 unresolved, 0 unparseable)
=== MUTATION_GATE_OK ===
```

The 15 earlier controls are unchanged in the same table: M5 is
`EQUIVALENT(M5_EQUIVALENCE)`, M12 is `REFUSED(vacuous)` with the kernel-backed
`VACUOUS_CONTRACT` lines, M13–M15 stay `REJECTED(structure)`, and no mutant survives.

## 4. Assurance level on every verdict (T11.69.2)

The level is **derived**, not a constant:

```
assurance_of ~structured ~arith_decided ~machine_nonvacuous
  = 0 if not structured
  = 3 if machine_nonvacuous
  = 2 if arith_decided
  = 1
```

`assurance_name` maps any `n >= 3` to `"L3"`, so L4 (concrete executable witness) and L5
(universally checked executable theorem) are unreachable from this gate, which has neither an
executable witness nor a theorem. The concrete-only path always passes
`machine_nonvacuous=false`, so it is capped at L2; the whole-statement path reaches L3 only when
some instance had every machine premise evaluated on the model and held.

Concrete-only r3 (the postcondition/arithmetic path):

```
VERDICT .../go-addmulvvw-statement-r3.txt = ACCEPT (premises: arithmetic=7/7 uninterpreted=6 [nonoverlapping x6]) [assurance=L2]
```

Whole-statement r2 and r3:

```
WHOLE_VERDICT .../go-addmulvvw-statement-r2.txt = REFUTED (exit 1) [assurance=L3]
WHOLE_VERDICT .../go-addmulvvw-statement-r3.txt = WITNESSED (exit 0) [assurance=L3]
```

Partition (structure) r3:

```
PATH_PARTITION .../go-addmulvvw-statement-r3.txt :: exhaustive=yes exclusive=yes adx_state=yes generic_state=yes shared_pre=s domain=byte[0..255] (256 values) assurance=L3
```

## 5. Whole-statement tables (unchanged)

```
WHOLE_TABLE .../go-addmulvvw-statement-r2.txt witness_satisfies=18 concrete_refutes=6 input_inadmissible=0 vacuous_contract=0 witness_failed_unresolved=0 unsupported=0
WHOLE_TABLE .../go-addmulvvw-statement-r3.txt witness_satisfies=18 concrete_refutes=0 input_inadmissible=6 vacuous_contract=0 witness_failed_unresolved=0 unsupported=0
```

r2 is still refused by the structure gate (`STRUCTURE_REFUSAL ... missing implication`), and r3
is still accepted (`STRUCTURE_ACCEPT`).

## 6. Offline control test (gate half of T11.69.6)

`tests/spec_gate_controls.rs` runs the gate once through the committed driver:

```
tools/cap.sh 8G -- cargo test --offline --test spec_gate_controls -- --nocapture
```

```
running 2 tests
test spec_gate_source_keeps_the_full_domain_and_the_assurance_cap ... ok
test spec_gate_refutes_r2_witnesses_r3_and_refuses_m16 ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 10.08s
cap.sh: group=30675 rc=0 sampled_group_peak_rss_kb=59004 max_process_vmhwm_kb=87504
```

The executable test asserts, from one `--selfcheck` run:

- `SELFCHECK r2 = REFUTED (exit 1) [assurance=L3]`
- `SELFCHECK r3 = WITNESSED (exit 0) [assurance=L3]`
- `SELFCHECK concrete-only(r3) assurance=L2` and no `assurance=L4`/`assurance=L5` anywhere
- the r2 `18/6/0` and r3 `18/0/6` whole-statement tables
- `PARTITION_M16_OLD = ACCEPT` and `SELFCHECK M16 = REFUSED`, with `b = 42` named

The two statement fixtures are asserted present **before** the stamped-image check, so deleting
either file fails the test even when the HOL image is absent. When `.bench/hol-light-stamp3` (or
`$HOL_LIGHT_DIR`) is missing, the executable half is skipped with a printed reason rather than
failing, because the image is git-ignored; the source-contract test still runs. On this host the
whole test takes about ten seconds, well under the two-minute budget. The ledger half of
T11.69.6 (`--check-dimensions` refusing the flipped negative) is not this task and remains open.

## 7. Statement digests (unchanged before and after)

```
bd9cb0b79aec20de16ca119a1cbdf06fc7ec92578a7116c7dcad75f463e8730f  research/specs/go-addmulvvw-statement-r2.txt
32ba37264840e9664f0511c6c0a3276ea029ce0a1faad877ba05fbdc26435262  research/specs/go-addmulvvw-statement-r3.txt
```

`cargo test --offline --lib`: `800 passed; 0 failed`.

## 8. Honest limits

- The `MAYCHANGE` frame and the `ensures` typing are still not modelled (T11.68.4); the
  consequent check is syntactic by design, because the stripped kernel cannot type it. The POST
  guarantee the clause carries is evaluated separately.
- Exhaustiveness is established on the concrete byte model (the dispatch read is the only
  free byte), not as a theorem over the typed predicates. A partition theorem over
  `P_ADX`/`P_generic` remains the long-term goal.
- `PARTITION_M16_OLD` is evidence that the *old* check was insufficient, retained as a control;
  it is not a claim that the gate now accepts a sample anywhere in the freeze path. The freeze
  path always uses all 256 values.
