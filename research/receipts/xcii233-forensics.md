# XCII.233 — Forensic residual diagnosis for XCII.8–9

- **Date:** 2026-12-06
- **Branch / HEAD:** `staging` @ `7425b872f12cf6f8e7bcda833a77f85e6c3c530e`
  (no branch, commit, or push made by this subagent)
- **Task:** implement a narrow, typed local FRF layer outside the trusted
  checker, and replay XCII.8–9 as a populated forensic ledger.
- **Outcome:** the typed layer compiles, the six active controls pass, the
  XCII.8–9 fixture is populated and byte-deterministic, clippy is clean, and the
  full suite passes. No kernel call was added and no upstream benchmark proof
  was read or modified.

## 1. Scope and trust boundary

`src/tools/forensics.rs` is **exploration-plane data**. It is exported from
`src/tools/mod.rs`, but it is not on the native verdict path: `native::check`
never calls it. The ledger is not a certificate, and an admitted support leaf is
not a true proposition. This is stated in the module documentation and in every
serialised ledger (`"plane": "exploration"`, `"trusted_checker": false`, and an
explicit `note`).

No external FRF runtime was imported. There are no new dependencies
(`Cargo.toml` is unchanged) and no HOL or kernel calls.

## 2. The typed layer

The public types are:

```rust
pub struct AssumptionId(pub String);
pub struct TransformationId(pub String);
pub struct ObligationId(pub String);
pub enum AssumptionClass { Logical, Semantic, Implementation, Environmental, Physical, Institutional }
pub struct Assumption { pub id: AssumptionId, pub class: AssumptionClass, pub statement: String }
pub struct FactId(pub String);
pub struct AssumptionUse {
    pub assumption: AssumptionId,
    pub transformation: TransformationId,
    pub obligation: ObligationId,
    pub context: String,
    pub required_facts: Vec<FactId>,
    pub retained_facts: Vec<FactId>,
    pub discarded_facts: Vec<FactId>,
}
pub enum DefeaterStatus { Open, Diagnosed, Refuted, LocallyResolved, UniversallyDischarged, Stale, Unknown }
pub struct Defeater { pub id: String, pub claim: String, pub status: DefeaterStatus, pub evidence: Vec<String>, pub scope: String }
```

`ForensicLedger` also carries an explicit `FailureClassRecord` list so the two
failure classes cannot silently collapse into one entry. A record names the
class, the defeater that evidences it, and a description.

The load-bearing rules:

- `add_use` refuses a use whose `assumption` id was not declared.
- `trace_unavailable(fact)` returns the uses whose `required_facts` contain the
  fact but whose `retained_facts` do not. A fact listed in `discarded_facts` is
  **not** excluded: an explicit discard documents the loss but does not preserve
  the relationship. The trace describes availability, not intent.
- `transition(id, Refuted)` is refused without non-blank evidence.
- `transition(id, UniversallyDischarged)` is refused unless an evidence entry
  begins with the typed prefix `universal-proof:`. A local repair, even a
  successful one, never carries that prefix.
- `transition(id, Stale)` is allowed without evidence.

## 3. The XCII.8–9 ledger

The ledger is committed at `research/forensics/xcii8-9.json`. Its contents:

**Assumption.** `A-XCII8-FLAG-ELIM`, class `implementation`:

> eliminating the flag definition does not remove any relationship necessary
> for the remaining obligation (scope: `ACCUMULATE_ARITH_TAC` on the x86 non-alt
> P-521 triple)

**Use.** One use, scoped to one transformation of one obligation:

| field | value |
|---|---|
| assumption | `A-XCII8-FLAG-ELIM` |
| transformation | `ACCUMULATE_ARITH_TAC/SUBST_ALL_TAC` |
| obligation | `x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT/residual-s9` |
| context | x86 non-alt P-521 tripling; dual-carry adcx/adox seed; `BITBLAST_THEN` |
| required | `OF_4 = bit 8 (n_8)` (the signed overflow of the `word_shl`-54 doubling is the rotation seed); `carry_s9` is constrained by the seed `OF_4` |
| retained | the linear digit equation for `s9` with the uninterpreted `bitval(ival ...)` atom |
| discarded | the rotation-seed relation; `(2^64 <= A) <=> carry_s9` (the flag equivalence `SUBST_ALL_TAC` discards) |

**Defeaters and statuses.**

| id | claim | status |
|---|---|---|
| `D-XCII8-MACHINE-DEFECT` | the residual failure is a machine-code defect in `bignum_triple_p521` | `refuted` |
| `D-XCII8-MISSING-FLAG` | the abstraction lost the relation between the signed-overflow flag and bit 8 of the top limb | `diagnosed` |
| `D-XCII8-RANGE-INSUFFICIENCY` | range insufficiency alone explains the free rotation seed | `unknown` |
| `D-XCII8-REPRESENTATION` | the backend can interpret the relation once it is written as an equivalent arithmetic expression | `diagnosed` |
| `D-XCII8-9-DISPOSITION` | the XCII.8 residual obligation is closed by the rotation-seed route | `locally_resolved` |

**Disposition scope.** `D-XCII8-9-DISPOSITION` is scoped to
`x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT` only. It is explicitly **not**
`UniversallyDischarged`, and it does not assert that the compiler assumption was
the unique root cause.

**Failure classes, recorded separately.**

| class | defeater |
|---|---|
| `semantic-dependency-loss` | `D-XCII8-MISSING-FLAG` |
| `representation-incompatibility` | `D-XCII8-REPRESENTATION` |

The representation entry records the XCII.9 observation that the equivalent
form `1 - bitval(bit 8 n_8)` via `BITVAL_NOT` stayed SAT even with
`TEKMERION_SLICE_CONTROL=full`, while only the `~(bit 8 n_8)` form closed. The
semantic entry records the missing signed-overflow relation. They are tied to
distinct defeaters and a test enforces the distinctness.

## 4. Trace result for the free rotation seed

The control `trace_unavailable_finds_the_lost_flag_relationship` passes. Given
the fact

```
OF_4 = bit 8 (n_8) (the signed overflow of the word_shl-54 doubling is the rotation seed)
```

`trace_unavailable` returns exactly one use: the
`ACCUMULATE_ARITH_TAC/SUBST_ALL_TAC` use on
`x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT/residual-s9`. The fact is in
`required_facts`, absent from `retained_facts`, and present in
`discarded_facts`. The test asserts all four facts explicitly, including that
the documented discard does not hide the loss.

This is the backward dependency trace: the residual exposed the seed carry as
free, and the trace identifies the transformation at which the required
relationship ceased to be available.

## 5. Status transitions

The fixture is built through the transition API rather than by writing final
statuses directly. The recorded transitions are:

| defeater | from | to |
|---|---|---|
| `D-XCII8-MACHINE-DEFECT` | `open` | `refuted` |
| `D-XCII8-MISSING-FLAG` | `open` | `diagnosed` |
| `D-XCII8-RANGE-INSUFFICIENCY` | `open` | `unknown` |
| `D-XCII8-REPRESENTATION` | `open` | `diagnosed` |
| `D-XCII8-9-DISPOSITION` | `open` | `locally_resolved` |

The machine-defect transition is permitted by concrete execution evidence. The
disposition transition is permitted as a local resolution. A separate control
(`a_local_repair_cannot_discharge_universally`) attempts
`locally_resolved -> universally_discharged` on the disposition and is refused;
the same control shows the gate is not a blanket refusal by discharging a
defeater whose evidence begins with `universal-proof:`.

## 6. Fixture determinism

`ForensicLedger::render_json` is canonical: object keys are emitted in
`BTreeMap` order and collections preserve insertion order. The active control
`the_ledger_is_deterministic` serialises twice, compares the bytes, and compares
the committed fixture byte for byte.

The fixture is written only by the ignored
`regenerate_the_xcii8_9_fixture` test; an ordinary run can never rewrite the
expected bytes.

```
$ wc -c research/forensics/xcii8-9.json
3653 research/forensics/xcii8-9.json
$ sha256sum research/forensics/xcii8-9.json
2e3d681dd6954fad2f268b9abf8d35db6c8e4ebc27d516041ef29fbcd9b8e99e  research/forensics/xcii8-9.json
$ python3 -m json.tool research/forensics/xcii8-9.json > /dev/null && echo "json.tool: valid"
json.tool: valid
```

## 7. Tests

`tests/xcii233_forensics.rs` implements the six required controls:

1. `a_use_with_an_unknown_assumption_is_refused`
2. `trace_unavailable_finds_the_lost_flag_relationship`
3. `a_local_repair_cannot_discharge_universally`
4. `refuted_requires_evidence_and_stale_does_not`
5. `the_two_failure_classes_are_distinct`
6. `the_ledger_is_deterministic`

The ignored fixture writer is `regenerate_the_xcii8_9_fixture`.

### Test-environment guard

The first attempt gated fixture writing on a new test environment variable. The
repository's declared-variable guard refused it, which is correct: the variable
was not declared in `src/tools/config.rs`, and that file is outside this
brief's writable set. The verbatim failure was:

```
---- tools::config::tests::declared_test_vars_match_the_recorder stdout ----

thread 'tools::config::tests::declared_test_vars_match_the_recorder' (3865952) panicked at src/tools/config.rs:482:9:
assertion `left == right` failed: the TEKMERION_* variables the tests read and TEST_ENV_VARS disagree
  left: {"TEKMERION_FORENSICS_WRITE", "TEKMERION_RECORD_ANSWERS"}
 right: {"TEKMERION_RECORD_ANSWERS"}
```

The writer is now an `#[ignore]`d test, so no test environment variable and no
`config.rs` change are needed. The guard test passes.

## 8. Commands and tree health

`free -g` and `/proc/pressure/memory` at the start:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          45          55           0          25          80
Swap:            125          64          60
$ cat /proc/pressure/memory
some avg10=0.26 avg60=1.32 avg300=0.74 total=1145422675
full avg10=0.24 avg60=1.21 avg300=0.68 total=1132460094
```

Every heavy command ran through `tools/cap.sh`. The exact `cap.sh` summary lines
observed follow.

```
tools/cap.sh --timeout 300 12G -- cargo test --offline --test xcii233_forensics -- --ignored
cap.sh: group=3877536 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

```
tools/cap.sh --timeout 300 12G -- cargo test --offline --test xcii233_forensics
running 7 tests
test regenerate_the_xcii8_9_fixture ... ignored, fixture bootstrap: run only to regenerate research/forensics/xcii8-9.json
test a_local_repair_cannot_discharge_universally ... ok
test a_use_with_an_unknown_assumption_is_refused ... ok
test refuted_requires_evidence_and_stale_does_not ... ok
test the_two_failure_classes_are_distinct ... ok
test trace_unavailable_finds_the_lost_flag_relationship ... ok
test the_ledger_is_deterministic ... ok

test result: ok. 6 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=3877591 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

```
tools/cap.sh --timeout 600 12G -- cargo test --offline --lib tools::config::tests::declared_test_vars_match_the_recorder
test tools::config::tests::declared_test_vars_match_the_recorder ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 449 filtered out; finished in 0.01s

cap.sh: group=3867734 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

```
tools/cap.sh --timeout 900 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.86s
cap.sh: group=3867800 rc=0 sampled_group_peak_rss_kb=78164 max_process_vmhwm_kb=49000
```

```
tools/cap.sh --timeout 900 12G -- cargo test --offline
    Doc-tests tekmerion
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.03s

cap.sh: group=3868045 rc=0 sampled_group_peak_rss_kb=296040 max_process_vmhwm_kb=282416
```

```
tools/cap.sh --timeout 600 12G -- cargo test --offline --lib --quiet
test result: ok. 450 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.05s

cap.sh: group=3876989 rc=0 sampled_group_peak_rss_kb=63384 max_process_vmhwm_kb=37940
```

The first full-suite run (before the generator was moved to an ignored test)
failed through the guard above; its summary line is recorded, not hidden:

```
cap.sh: group=3865848 rc=101 sampled_group_peak_rss_kb=25112 max_process_vmhwm_kb=25112
```

After the fix, the full suite completed with `rc=0`. A quiet full run was also
taken to keep the per-binary count summary compact; its last binary and
doc-test lines are in the commands above, followed by:

```
cap.sh: group=3872747 rc=0 sampled_group_peak_rss_kb=295480 max_process_vmhwm_kb=282768
```

## 9. Honest limits

- **No FRF import.** There is no external runtime, no new dependency, and no
  network access. The layer is local and typed.
- **The ledger is descriptive.** It records where a relationship ceased to be
  available and what was later repaired. It is not a certificate and does not
  decide truth. An admitted support leaf is not a true proposition.
- **Scoping is per use.** The `AssumptionUse` scope is one transformation of one
  obligation. The disposition is scoped to
  `x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT`. A repaired obligation does
  not prove that the compiler assumption was the unique root cause.
- **Not universal.** `D-XCII8-9-DISPOSITION` is `LocallyResolved`, not
  `UniversallyDischarged`. The transition API refuses the latter without an
  evidence entry that begins with `universal-proof:`.
- **The two failure classes stay separate.** Semantic dependency loss is
  evidenced by the missing signed-overflow relation; representation
  incompatibility is evidenced by the equivalent arithmetic form still staying
  SAT. The latter is a diagnosis of why the backend failed, not a claim that the
  two classes are independent in every incident.
- **The range hypothesis is unresolved.** It remains `Unknown`; this receipt does
  not promote it to a diagnosis.
- **No upstream benchmark or proof was modified.** The only files written are the
  ones this brief permits: the new module, one export line, the fixture, the
  test, and this receipt.
