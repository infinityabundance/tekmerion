# XCII.687 — typed obstruction-directed relationship discovery (T11.111.2)

- **Date:** 2026-12-16
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **State at write time (`tools/receipt_state.sh`):**

```text
base=f1d706c5a8ad9129b4bb890b308ac179f3cffdb8 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

## 1. Deliverable

Extend obstruction-directed relationship discovery beyond unit `atom = 0` with
typed relationship classes, exact verification against supplied machine
semantics/invariants before adoption, obstruction-directed ranking by
`r^T v != 0`, and a named typed refusal (or not-selected record) for every
non-adopted candidate. The historical `required_relationships` API and its
output are unchanged; the new entry points are additive.

### New module: `src/tools/arith_derive/relationship_discovery.rs`

- `RelationshipClass` — `Unit`, `Equality`, `AffineConservation`, `Bounds`,
  `Congruence`, `ProductDecomposition`, `InductiveRecurrence`.
- `RelationshipCandidate` — typed candidates with deterministic `render()`,
  `class()`, and `linear_relation()`:
  - `Unit { atom }` -> `atom = 0` (or `1 = 0` when `atom` is `None`);
  - `Equality { left, right }` -> `left - right = 0`;
  - `AffineConservation { x, a, y, b, c }` -> `a*x + b*y - c = 0`;
  - `Congruence { x, y, modulus, quotient_atom }` -> requires an explicit
    quotient-witness atom `q`; only then is it the exact linear relation
    `x - y - modulus*q = 0`. Missing witness returns
    `NeedsQuotientWitness`; zero modulus returns `InvalidCandidate`.
  - `InductiveRecurrence { state, next_state, driver, step }` —
    `RecurrenceStep::Affine` translates exactly to
    `next_state - a*state - b*driver - c = 0`; `RecurrenceStep::Opaque`
    returns `UncertifiedRecurrence`.
  - `Bounds { atom, lower, upper }` returns `NeedsNonnegativityWitness`
    (inverted bounds return `InvalidCandidate`).
  - `ProductDecomposition { x, y, low, base, high }` returns `NonlinearTerm`
    for `x * y` instead of dropping or linearising the term.
- `RelationshipRefusal` — typed refusal reasons:
  `NeedsNonnegativityWitness`, `NonlinearTerm`, `NeedsQuotientWitness`,
  `UncertifiedRecurrence`, `UnsupportedClass`, `FalseUnderFacts`,
  `NotEntailed`, `InvalidCandidate`.
- `RelationshipVerifier` — explicit verifier/certification interface
  (`verify_candidate`), failing closed when a verifier cannot certify.
- `MachineSemantics` — supplied exact semantics/invariants facts; implements
  `RelationshipVerifier`:
  - for linear-translatable candidates, computes
    `find_certificate_with_budgets(&semantics.facts, relation)` and adopts only
    when the relation is in the exact rational span, recording
    `VerificationEvidence::ExactLinearSpan { semantics_facts, rank_facts,
    rank_with_relation, lambda, denominator, mu }`;
  - when not in span, distinguishes exact refutation (`facts ∪ {relation}`
    derives `1 = 0` -> `FalseUnderFacts`) from merely unproven (`NotEntailed`);
  - propagates budget stops as `ObstructionRefusal::Budget`.
- `discover_relationships_with_verifier`,
  `discover_relationships_with_candidates`,
  `discover_relationships_with_budgets`, `discover_relationships`:
  - returns `Ok(None)` when the target is already in span;
  - recomputes the exact obstruction each step, evaluates every supplied
    candidate, ranks certified candidates by exact `|r^T v|` (zero-dot
    candidates recorded as not selected), adds the best certified nonzero-dot
    relation, stops when the target enters span or records a terminal step
    with `selected = None` and residual obstruction;
  - performs the same deterministic inclusion-minimal deletion pass and
    verifies minimality from scratch;
  - records every candidate evaluation per step and a terminal
    `CandidateDisposition` (`Adopted`, `AdoptedRemovedByMinimisation`,
    `NotSelected`, `Refused`) for every supplied candidate.

### Additive residual bridge: `src/tools/arith_derive/defect.rs`

- `AlgebraicResidual::discover_relationships(...)`
- `discover_relationships_for_fact_set(...)`
- `discover_relationships_for_residual(...)`

These convert the certified fact set and residual through the existing
`linear_form_of_relation` (refusing outside the linear fragment) and call the
new discovery API. Existing `required_relationships` bridge functions are
unchanged.

### Exports

`src/tools/arith_derive/mod.rs` adds `mod relationship_discovery;` and exports
the new public types/functions additively.

## 2. Development-corpus demonstration (exact fixture and digest)

The demonstration fixture is derived from the montmul product-split /
reduction-round row shape, with base `B = 2^64` and the `qlo = cur` pin omitted
from the current facts but present in supplied machine semantics.

Test `montmul_derived_development_corpus_demo_closes_and_records_typed_refusals`
in `tests/obstruction_relationships.rs` runs:

```text
env TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii687/sessions.jsonl \
  CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
  tools/cap.sh --timeout 900 6G -- \
  cargo test --offline --test obstruction_relationships -- --nocapture
```

Verbatim canonical output and exact digest:

```text
fixture=montmul-derived-product-split
facts=[-18446744073709551616*qh+-1*qlo+1*qprod]
target=-1*cur+-18446744073709551616*qh+1*qprod
semantics=[-18446744073709551616*qh+-1*qlo+1*qprod, -1*cur+1*qlo]
obstruction class=MissingMachineStateRelation rule=structural:atom-absent-from-facts:cur witness=v = -1 * cur; e^T v = 1
closed=true minimal=true relationships=1
adopted class=equality candidate=qlo = cur relation=-1*cur+1*qlo dot=1 verification=ExactLinearSpan(semantics_facts=2,rank=2/2,lambda=[0,1],D=1,mu=[0,1])
trace step=1 witness=v = -1 * cur; e^T v = 1 selected=equality facts_after=2 retained=true
  eval candidate=0 class=equality render=qlo = cur dot=1 outcome=adopted
  eval candidate=1 class=bounds render=0 <= qlo <= 18446744073709551615 dot=none outcome=refused(bounds `0 <= qlo <= 18446744073709551615` need a supplied nonnegativity/range witness)
  eval candidate=2 class=product_decomposition render=qh * cur = qlo + 18446744073709551616*qprod dot=none outcome=refused(candidate class product_decomposition contains nonlinear term `qh * cur` outside the rational linear-equality fragment)
  eval candidate=3 class=inductive_recurrence render=s_next = F(s, d) [F(s, d) is not affine] dot=none outcome=refused(recurrence `s_next = F(s, d)` is uncertified: F(s, d) is not affine)
  eval candidate=4 class=congruence render=qlo = cur (mod 2) [no quotient witness] dot=none outcome=refused(congruence `qlo = cur (mod 2)` needs an explicit quotient-witness atom; modular arithmetic is not interpreted silently)
disposition candidate=0 class=equality status=adopted(0)
disposition candidate=1 class=bounds status=refused(bounds `0 <= qlo <= 18446744073709551615` need a supplied nonnegativity/range witness)
disposition candidate=2 class=product_decomposition status=refused(candidate class product_decomposition contains nonlinear term `qh * cur` outside the rational linear-equality fragment)
disposition candidate=3 class=inductive_recurrence status=refused(recurrence `s_next = F(s, d)` is uncertified: F(s, d) is not affine)
disposition candidate=4 class=congruence status=refused(congruence `qlo = cur (mod 2)` needs an explicit quotient-witness atom; modular arithmetic is not interpreted silently)

demo canonical sha256=8482f5c5f07935aa95e778f54655fb1c7ab46a78289b1cf28c63c5eba256e99f
test montmul_derived_development_corpus_demo_closes_and_records_typed_refusals ... ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=3435759 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.025
```

## 3. Tests added

`tests/obstruction_relationships.rs` (14 tests):

1. `unit_candidate_is_adopted_and_closes_exactly`
2. `equality_candidate_is_adopted_and_closes_exactly`
3. `affine_conservation_candidate_is_adopted_and_closes_exactly`
4. `bounds_candidate_is_refused_by_name_without_linearisation`
5. `congruence_requires_an_explicit_quotient_witness_and_verifies_exactly`
6. `product_decomposition_is_refused_as_a_nonlinear_term`
7. `affine_recurrence_is_adopted_and_opaque_recurrence_is_refused`
8. `false_candidate_with_nonzero_obstruction_effect_is_rejected_by_name`
9. `unentailed_candidate_fails_closed_without_a_refutation`
10. `obstruction_ranking_selects_nonzero_dot_and_records_zero_effect_as_not_selected`
11. `explicit_verifier_interface_fails_closed_with_typed_unsupported_class`
12. `new_budget_stop_propagates_as_a_typed_obstruction_refusal`
13. `montmul_derived_development_corpus_demo_closes_and_records_typed_refusals`
14. `existing_required_relationships_unit_behaviour_is_unchanged`

The exact verification helper in the test reconstructs both
`relation = Σ λ_i · semantics_fact_i` and
`D · relation = Σ μ_i · semantics_fact_i` from the recorded certificate
coefficients.

## 4. Validation (actual verbatim output)

All heavy commands were run after `sh tools/mem_guard.sh --cap 6G`, with
`CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0` and
`TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii687/sessions.jsonl`.
Memory guard allowed every run (available 34–35 GB against the 6 GB cap); no cap
fired.

### 4a. Targeted tests

```text
$ sh tools/mem_guard.sh --cap 6G; env TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii687/sessions.jsonl CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 900 6G -- cargo test --offline --test obstruction_witness --test tools_arith_derive --test obstruction_relationships --test required_relationships -- --quiet
mem_guard: available_gb=35 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=11 chosen_gb=6 verdict=allow reason=ok
    Finished `test` profile [optimized] target(s) in 0.01s
     Running tests/obstruction_relationships.rs (target/debug/deps/obstruction_relationships-f3bd8162eb67a38c)

running 14 tests
..............
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/obstruction_witness.rs (target/debug/deps/obstruction_witness-a5fe94cbb668beab)

running 6 tests
......
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/required_relationships.rs (target/debug/deps/required_relationships-2102b4f00d6116ac)

running 6 tests
......
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/tools_arith_derive.rs (target/debug/deps/tools_arith_derive-1550f17d84c69c8f)

running 184 tests
....................................................................................... 87/184
....................................................................................... 174/184
..........
test result: ok. 184 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.26s

cap.sh: group=3435827 rc=0 sampled_group_peak_rss_kb=188900 max_process_vmhwm_kb=60360 elapsed_s=1.299
```

### 4b. Relevant lib tests

```text
$ sh tools/mem_guard.sh --cap 6G; env TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii687/sessions.jsonl CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 6G -- cargo test --offline --lib arith_derive
mem_guard: available_gb=35 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=11 chosen_gb=6 verdict=allow reason=ok
    Finished `test` profile [optimized] target(s) in 56.18s
     Running unittests src/lib.rs (target/debug/deps/tekmerion-38b5a501613dd75e)

running 382 tests
...
test result: ok. 382 passed; 0 failed; 0 ignored; 0 measured; 665 filtered out; finished in 2.06s

cap.sh: group=3416099 rc=0 sampled_group_peak_rss_kb=1296576 max_process_vmhwm_kb=1271472 elapsed_s=4.022
```

(Key lines quoted from the rerun after the clippy-driven `Box<Fraction>`
size reduction; the full 382-test run passed.)

### 4c. Clippy

```text
$ sh tools/mem_guard.sh --cap 6G; env TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii687/sessions.jsonl CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 6G -- cargo clippy --offline --all-targets -- -D warnings
mem_guard: available_gb=35 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=11 chosen_gb=6 verdict=allow reason=ok
    Checking tekmerion v0.5.6 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.33s
cap.sh: group=3412707 rc=0 sampled_group_peak_rss_kb=71648 max_process_vmhwm_kb=48532 elapsed_s=0.372
```

### 4d. Initial full test suite before the census refresh (resolved in §5)

Command:

```text
$ sh tools/mem_guard.sh --cap 6G; env TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii687/sessions.jsonl CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 3600 6G -- cargo test --offline --no-fail-fast > /tmp/xcii687-fulltest.log 2>&1
mem_guard: available_gb=35 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=11 chosen_gb=6 verdict=allow reason=ok
```

Exact aggregate over the captured log (`/tmp/xcii687-fulltest.log`):

```text
$ python3 - <<'PY'
import re
from pathlib import Path
text = Path('/tmp/xcii687-fulltest.log').read_text()
results=[]
current=None
for line in text.splitlines():
    m=re.match(r'\s*Running (?:unittests )?(\S+) \(', line)
    if m:
        current=m.group(1)
        continue
    m=re.match(r'test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;', line)
    if m:
        results.append((current, m.group(1), int(m.group(2)), int(m.group(3)), int(m.group(4))))
print('binaries', len(results))
print('passed', sum(r[2] for r in results))
print('failed', sum(r[3] for r in results))
print('ignored', sum(r[4] for r in results))
print('failed_binaries', [r for r in results if r[1]!='ok'])
for line in text.splitlines():
    if line.startswith('test ') and line.endswith('FAILED'):
        print('FAILED_TEST:', line)
for line in text.splitlines():
    if line.startswith('error: test failed'):
        print(line)
print([l for l in text.splitlines() if l.startswith('cap.sh:')][-1])
PY
binaries 203
passed 2512
failed 1
ignored 9
failed_binaries [('tests/evidence_lifecycle.rs', 'FAILED', 25, 1, 0)]
FAILED_TEST: test regenerated_dimensions_reproduce_the_hand_guided_row ... FAILED
error: test failed, to rerun pass `--test evidence_lifecycle`
cap.sh: group=3425044 rc=101 sampled_group_peak_rss_kb=432764 max_process_vmhwm_kb=408072 elapsed_s=32.933
```

Failure detail (verbatim key lines from the run):

```text
test regenerated_dimensions_reproduce_the_hand_guided_row ... FAILED

thread 'regenerated_dimensions_reproduce_the_hand_guided_row' (3424797) panicked at tests/evidence_lifecycle.rs:237:5:
the reproducibility census must move with the 279-row population and the refreshed emitter source; output:
...
currently_reproducible: yes=0 no=46 unknown=233
...
test result: FAILED. 25 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.11s

error: test failed, to rerun pass `--test evidence_lifecycle`
```

Why: `tools/evidence_dimensions.py::emitter_source_identity` hashes
`Cargo.toml`, `Cargo.lock`, and every `src/**/*.rs` file. This task
intentionally edits/adds files under `src/tools/arith_derive/`, so the
committed `emitter_source_sha256` in `research/axis-a/current-emission.csv`
became stale and the historical regeneration honestly reported
`currently_reproducible` as `unknown`. This was resolved in the follow-up
§5 by refreshing the derived canonical artifacts through the repository
tools. No existing arithmetic test failed, and the added 14 tests were
included in the 2,512 passed at that point.

### 4e. Proof tree lock and exposure log

```text
$ python3 tools/proof_access.py status
{
  "content_read": false,
  "counts": {
    "dirs": 7,
    "files": 1393
  },
  "exposure_log": "research/axis-a/proof-consultations.jsonl",
  "locked": true,
  ...
}
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

All three proof roots remained locked (`true`), and the committed exposure log
remained 0 lines. No human proof file was opened, read, or chmod-ed; no HOL
command was run.

## 5. Follow-up: derived canonical artifact refresh and final test summary

The 279 task ids were extracted from the current pre-refresh
`research/axis-a/current-emission.csv` (copied to
`.bench/xcii687/emission-before.csv`, tasks in `.bench/xcii687/tasks.txt`):

```text
$ mkdir -p .bench/xcii687 && cp research/axis-a/current-emission.csv .bench/xcii687/emission-before.csv && python3 - <<'PY'
import csv
from pathlib import Path
rows = list(csv.DictReader(Path('research/axis-a/current-emission.csv').open(newline='')))
tasks = [r['task'] for r in rows]
assert len(rows) == 279, len(rows)
assert len(set(tasks)) == 279, len(set(tasks))
assert all(tasks), 'empty task id'
Path('.bench/xcii687/tasks.txt').write_text('\n'.join(tasks) + '\n')
print('rows', len(rows))
print('unique_tasks', len(set(tasks)))
print('first', tasks[0])
print('last', tasks[-1])
PY
rows 279
unique_tasks 279
first arm.bignum_add.BIGNUM_ADD_CORRECT
last x86.word_popcount.WORD_POPCOUNT_CORRECT
```

Debug emitters rebuilt from the current source under the 6G cap with debug off:

```text
$ sh tools/mem_guard.sh --cap 6G; env TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii687/sessions.jsonl CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 6G -- cargo build --offline --bin emit --bin emit_x86
mem_guard: available_gb=35 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=11 chosen_gb=6 verdict=allow reason=ok
   Compiling tekmerion v0.5.6 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 12.47s
cap.sh: group=3437018 rc=0 sampled_group_peak_rss_kb=2343404 max_process_vmhwm_kb=2380568 elapsed_s=12.490
$ sha256sum target/debug/emit target/debug/emit_x86
a48e7028262be67725dbd99e3e69653272a0e8b93f0b17ef54307707eef276d5  target/debug/emit
b3414a3d4fa373cf75d2336871ee82273828cc59158e1a71884331a5ff0aa892  target/debug/emit_x86
```

Census refresh, same invocation/spent manifests as XCII.685, using the current
279 task ids:

```text
$ sh tools/mem_guard.sh --cap 6G; env TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii687/sessions.jsonl tools/cap.sh --timeout 3600 6G -- python3 tools/emission_census.py --tasks-file .bench/xcii687/tasks.txt --spent-manifest .bench/xcii558/spent-arm-demont.json --spent-manifest research/axis-a/disclosed-development-allowlist.json --out research/axis-a/current-emission.csv
mem_guard: available_gb=35 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=11 chosen_gb=6 verdict=allow reason=ok
wrote research/axis-a/current-emission.csv rows=279
compiler_revision f1d706c5a8ad9129b4bb890b308ac179f3cffdb8
emitter_source_sha256 671fba0faa5d95886774dbc3aac8f9f4109b4ea0f51e7b761855c08c4154e429
```

Captured cap ledger record for that census invocation (verbatim line from
`.bench/xcii687/sessions.jsonl`):

```text
{"elapsed_s":239.088,"epoch_s":1797434425,"group":3437494,"max_process_vmhwm_kb":190596,"rc":0,"sampled_group_peak_rss_kb":335712}
```

Before/after census comparison (only the four identity columns moved; 279 rows,
233 yes / 46 no unchanged):

```text
$ python3 - <<'PY'
import csv, json
from collections import Counter
before = list(csv.DictReader(open('.bench/xcii687/emission-before.csv', newline='')))
after = list(csv.DictReader(open('research/axis-a/current-emission.csv', newline='')))
print('before_rows', len(before))
print('after_rows', len(after))
print('before_tasks_unique', len({r['task'] for r in before}))
print('after_tasks_unique', len({r['task'] for r in after}))
print('task_order_identical', [r['task'] for r in before] == [r['task'] for r in after])
cols = list(before[0].keys())
for col in cols:
    changed = sum(1 for b, a in zip(before, after) if b[col] != a[col])
    print(f'{col} changed={changed}')
print('before_matches', dict(Counter(r['matches'] for r in before)))
print('after_matches', dict(Counter(r['matches'] for r in after)))
for col in ['emitted_sha256','audit_sha256','matches','command','emission_path','task']:
    vals_b = Counter(r[col] for r in before)
    vals_a = Counter(r[col] for r in after)
    print(f'{col}_same={vals_b == vals_a}')
print('unique_after_compiler_revision', sorted({r['compiler_revision'] for r in after}))
print('unique_after_emitter_source_sha256', sorted({r['emitter_source_sha256'] for r in after}))
print('unique_after_emitter_sha256', sorted({r['emitter_sha256'] for r in after}))
print('unique_after_emitter_bytes_sha256', sorted({r['emitter_bytes_sha256'] for r in after}))
PY
before_rows 279
after_rows 279
before_tasks_unique 279
after_tasks_unique 279
task_order_identical True
task changed=0
emission_path changed=0
emitted_sha256 changed=0
audit_sha256 changed=0
matches changed=0
command changed=0
compiler_revision changed=279
emitter_sha256 changed=279
emitter_bytes_sha256 changed=279
emitter_source_sha256 changed=279
before_matches {'yes': 233, 'no': 46}
after_matches {'yes': 233, 'no': 46}
emitted_sha256_same=True
audit_sha256_same=True
matches_same=True
command_same=True
emission_path_same=True
task_same=True
unique_after_compiler_revision ['f1d706c5a8ad9129b4bb890b308ac179f3cffdb8']
unique_after_emitter_source_sha256 ['671fba0faa5d95886774dbc3aac8f9f4109b4ea0f51e7b761855c08c4154e429']
unique_after_emitter_sha256 ['a48e7028262be67725dbd99e3e69653272a0e8b93f0b17ef54307707eef276d5', 'b3414a3d4fa373cf75d2336871ee82273828cc59158e1a71884331a5ff0aa892']
unique_after_emitter_bytes_sha256 ['a48e7028262be67725dbd99e3e69653272a0e8b93f0b17ef54307707eef276d5', 'b3414a3d4fa373cf75d2336871ee82273828cc59158e1a71884331a5ff0aa892']
```

Derived-artifact refresh and canonical checks (all capped, rc=0):

```text
$ ... python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 279
  changed 0
  emitter_source_sha256 671fba0faa5d95886774dbc3aac8f9f4109b4ea0f51e7b761855c08c4154e429
cap.sh: group=3443734 rc=0 ... elapsed_s=0.091
$ ... python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 279
dimensions_checked 2511
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
cap.sh: group=3443880 rc=0 ... elapsed_s=0.057
$ ... python3 tools/current_evidence.py --check
BASE_ROWS 279
EVENTS_APPLIED 165
REJECTIONS 0
ACCEPTED_TASKS 279
RESOLVED_IDENTITIES 279
MISSING 0
cap.sh: group=3443933 rc=0 ... elapsed_s=0.039
$ ... sh tools/provenance_profiles.sh --check
OK: inference_profiles is fresh (29 measured, 249 unmeasured, 278 accepted)
cap.sh: group=3443986 rc=0 ... elapsed_s=0.023
$ ... python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (25793 bytes), research/dashboard.json (43745 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
cap.sh: group=3444030 rc=0 ... elapsed_s=0.253
$ ... python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
cap.sh: group=3444348 rc=0 ... elapsed_s=0.251
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

`research/axis-a/evidence-dimensions.csv` remained unmodified by the refresh
(`changed 0`); `research/axis-a/current-emission.csv` changed only the
`compiler_revision`, `emitter_sha256`, `emitter_bytes_sha256`, and
`emitter_source_sha256` columns across all 279 rows. Dashboard/CLAIMS moved only
the emitter/source identity lines; accepted count remains **279/898** with
unsupported **619** and matches **233 yes / 46 no**.

Final Rust tests after the refresh, all under the 6G cap with debug off:

```text
$ ... cargo test --offline --test evidence_lifecycle
running 26 tests
...
test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.09s
cap.sh: group=3444453 rc=0 sampled_group_peak_rss_kb=82996 max_process_vmhwm_kb=50272 elapsed_s=2.122
$ ... cargo test --offline --test obstruction_witness --test tools_arith_derive --test obstruction_relationships --test required_relationships -- --quiet
obstruction_relationships: 14 passed; 0 failed; 0 ignored
obstruction_witness: 6 passed; 0 failed; 0 ignored
required_relationships: 6 passed; 0 failed; 0 ignored
tools_arith_derive: 184 passed; 0 failed; 0 ignored
cap.sh: group=3444702 rc=0 sampled_group_peak_rss_kb=231276 max_process_vmhwm_kb=85816 elapsed_s=1.265
```

### 5a. Proof-access test race fix

A default parallel full-suite run after the refresh exposed a race inside
`tests/evidence_lifecycle.rs`: `a_genuine_promotion_with_a_bound_observation_passes`
temporarily unlocked the proof tree while
`regenerated_dimensions_reproduce_the_hand_guided_row` read a semantics file,
producing `PermissionError` on `.bench/s2n-bignum/x86/proofs/base.ml`. The race
was fixed by process-wide poison-safe synchronization in every test binary that
uses `proof_access` unlock/relock:

- `tests/evidence_lifecycle.rs`: added static `PROOF_ACCESS_LOCK: Mutex<()>` and
  `ProofAccessLock` (poison-safe `.lock().unwrap_or_else(|e| e.into_inner())`,
  Drop re-locks when the guard was acquired for an unlock section). All
  generator/proof-reading helpers (`run`, `run_hand_choices`, `assert_locked`)
  acquire the mutex; `run_unlocked` uses the Drop-relocking unlock guard.
- `tests/tools_derive.rs`: added the process-wide mutex and `ProofAccessGuard`
  whose Drop re-locks; `ProofUnlock` holds the guard across the persistent
  unlock and proof reads.
- `tests/tools_fcdist.rs`: added the process-wide mutex and `ProofAccessGuard`
  around the pinned-checkout unlock/report comparison, with Drop re-lock.
- `tests/xcii218_sealed_targets.rs`: replaced the bare `UNLOCK_LOCK` guard with
  `UnlockGuard` (Drop re-lock) and kept it held through `assert_locked` instead
  of dropping it early.
- `tests/xcii230_selector_invariance.rs`: added the process-wide mutex and
  `ProofAccessGuard` around selector generation, with Drop re-lock.

All assertions were preserved; temporary exposure logs are removed and the
committed `research/axis-a/proof-consultations.jsonl` remains empty.

Proof-access binaries after the fix (under the 6G cap, debug off):

```text
$ ... cargo test --offline --test evidence_lifecycle --test tools_derive --test tools_fcdist --test xcii218_sealed_targets --test xcii230_selector_invariance -- --quiet
running 26 tests
test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.88s
running 33 tests
test result: ok. 33 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.56s
running 7 tests
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.20s
running 5 tests
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.66s
running 3 tests
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.24s
cap.sh: group=3469885 rc=0 sampled_group_peak_rss_kb=418444 max_process_vmhwm_kb=245684 elapsed_s=11.216
```

Default parallel full-suite run after the fix (no `--test-threads=1`):

```text
$ sh tools/mem_guard.sh --cap 6G; env TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii687/sessions.jsonl CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 3600 6G -- cargo test --offline --no-fail-fast > /tmp/xcii687-fulltest-racefix.log 2>&1
mem_guard: available_gb=35 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=11 chosen_gb=6 verdict=allow reason=ok
```

Exact aggregate over that captured log:

```text
binaries 203
passed 2513
failed 0
ignored 9
failed_binaries []
cap.sh: group=3471031 rc=0 sampled_group_peak_rss_kb=808428 max_process_vmhwm_kb=408132 elapsed_s=33.879
```

Focused tests after the race fix:

```text
$ ... cargo test --offline --test obstruction_witness --test tools_arith_derive --test obstruction_relationships --test required_relationships -- --quiet
obstruction_relationships: 14 passed; 0 failed; 0 ignored
obstruction_witness: 6 passed; 0 failed; 0 ignored
required_relationships: 6 passed; 0 failed; 0 ignored
tools_arith_derive: 184 passed; 0 failed; 0 ignored
cap.sh: group=3481968 rc=0 sampled_group_peak_rss_kb=231632 max_process_vmhwm_kb=81996 elapsed_s=1.273
$ ... cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.5.6 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.11s
cap.sh: group=3483835 rc=0 sampled_group_peak_rss_kb=71732 max_process_vmhwm_kb=48560 elapsed_s=0.158
```

Python suite after the race fix:

```text
$ ... python3 -m unittest discover -s tests -p 'test_*.py'
Ran 110 tests in 8.932s

OK
cap.sh: group=3482377 rc=0 sampled_group_peak_rss_kb=177016 max_process_vmhwm_kb=234112 elapsed_s=8.982
```

Final lock state and temporary-log check:

```text
$ python3 tools/proof_access.py status | grep '"locked"' | head -3
  "locked": true,
      "locked": true,
      "locked": true,
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
$ find /tmp -maxdepth 2 -name 'proof-consultations.jsonl'
(no output)
```

## 6. Changed files

- `src/tools/arith_derive/relationship_discovery.rs` (new module)
- `src/tools/arith_derive/defect.rs` (additive residual bridge)
- `src/tools/arith_derive/mod.rs` (module wiring and additive exports)
- `tests/obstruction_relationships.rs` (new 14-test suite)
- `tests/evidence_lifecycle.rs` (proof-access mutex and panic-safe relock guard)
- `tests/tools_derive.rs` (proof-access mutex and panic-safe relock guard)
- `tests/tools_fcdist.rs` (proof-access mutex and panic-safe relock guard)
- `tests/xcii218_sealed_targets.rs` (guarded unlock scope through `assert_locked`)
- `tests/xcii230_selector_invariance.rs` (proof-access mutex and panic-safe relock guard)
- `research/axis-a/current-emission.csv` (tool-refreshed identity columns only)
- `research/CLAIMS.md`, `research/DASHBOARD.md`, `research/dashboard.json`
  (tool-regenerated from the refreshed census)
- `research/receipts/xcii687-obstruction-relationship-classes.md` (this receipt)

`git --no-optional-locks status --short` at diff time:

```text
 M research/CLAIMS.md
 M research/DASHBOARD.md
 M research/axis-a/current-emission.csv
 M research/dashboard.json
 M src/tools/arith_derive/defect.rs
 M src/tools/arith_derive/mod.rs
 M tests/evidence_lifecycle.rs
 M tests/tools_derive.rs
 M tests/tools_fcdist.rs
 M tests/xcii218_sealed_targets.rs
 M tests/xcii230_selector_invariance.rs
?? research/receipts/xcii687-obstruction-relationship-classes.md
?? src/tools/arith_derive/relationship_discovery.rs
?? tests/obstruction_relationships.rs
```

No commit, push, tag, merge, branch switch, or publish was performed. No
historical receipt, `TODO.md`, `research/decisions/**`, historical experiment
directory, `research/axis-a/coverage.csv`, `README.md`, or `CHANGELOG.md` was
edited. Canonical derived artifacts were updated only through the sanctioned
repository tools (`emission_census.py`, `evidence_dimensions.py`,
`research_dashboard.py`).

## 7. Limits and honesty notes

- This is candidate discovery/verification machinery with explicitly supplied
  candidates and supplied machine-semantics facts. It does not claim automatic
  discovery of relationships from raw assembly, new theorem coverage, or
  synthesis.
- Bounds, nonlinear product decompositions, and opaque recurrences are refused
  with named typed reasons (`NeedsNonnegativityWitness`, `NonlinearTerm`,
  `UncertifiedRecurrence`) rather than linearised. Congruence is only accepted
  when the candidate carries an explicit quotient-witness atom and the resulting
  exact linear relation is in the span of supplied semantics facts.
- `FalseUnderFacts` distinguishes a candidate refuted by the supplied exact
  facts from a merely unproven `NotEntailed` candidate; neither is adopted.
- The census refresh changed only emitter/compiler identity columns; emitted and
audit identities, `matches` (233 yes / 46 no), row order, and coverage/ledger
counts (279/898) are unchanged.
- The proof-access race is fixed under the default parallel test runner: the
  full Rust suite passes without `--test-threads=1` (2,513 passed / 0 failed /
  9 ignored), the proof tree remains locked, temporary exposure logs are
  deleted, and the committed exposure log stays at 0 lines.
- The standalone development-corpus fixture is derived from the montmul
  product-split/reduction-round row shape; it is not a benchmark coverage row.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=58 elapsed_s=740.696 max_session_s=239.088 nonzero_rc=7
<!-- END TEKMERION_HARNESS_SESSIONS -->
