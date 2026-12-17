# XCII.713 — obstruction-directed carry-bound discovery and canonical relational form (T11.113.5)

- **Date:** 2026-12-17
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`
- **State at write time (`tools/receipt_state.sh`):**

```text
base=cb7d571c4d094cecbcd1075fa89ee79e36043e0e branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

- **Deliverable:** extend the typed obstruction relationship discovery (XCII.687)
  with a concrete carry-bound candidate grounded in a decoded private
  development-corpus routine, verified under `MachineSemantics` with exact
  support/refusal paths; and add a typed canonical relational form/fingerprint
  and emit pre-flight using `state_transition` + `relational_ir`, with an exact
  named blocker for production emit wiring.  No coverage, synthesis, kernel-proof
  or official-evaluator claim is made.

## 1. Concrete obstruction-directed carry-bound discovery

### Typed extension (`src/tools/arith_derive/relationship_discovery.rs`)

- `RelationshipClass::CarryBound` (`carry_bound`) and
  `RelationshipCandidate::CarryBound { atom, upper, residue_atom }` represent
  `0 <= atom <= upper` with an explicit complement residue
  `residue_atom = upper - atom`.
- `SuppliedNonnegativityWitness { atom, lower, source }` and
  `MachineSemantics::with_nonnegativity` supply the inequality invariant
  explicitly; it is never inferred from syntax or linear facts.  A carry-bound
  candidate without a witness (or with a negative lower endpoint) is refused
  `NeedsNonnegativityWitness`.
- When the exact witness relation `atom + residue_atom - upper = 0` is in the
  exact rational span of supplied semantics facts and a supplied witness
  certifies `0 <= residue_atom`, the typed certificate is
  `VerificationEvidence::CertifiedCarryBound(Box<CarryBoundCertificate>)`,
  carrying the exact linear span coefficients and the supplied witness.  A
  refuted bound is `FalseUnderFacts`; an unentailed relation is `NotEntailed`;
  a zero-effect certified candidate is `NotSelected` with dot 0; a degenerate
  candidate (negative upper, empty residue or residue == atom) is
  `InvalidCandidate`.

### Concrete instance (private dev corpus)

The decoded fixture `tests/fixtures/xcii707/bignum_demont_dev_n4.dis`
(decoded from `research/dev-corpus/mont/bignum_demont_dev_n4.o`) yields six
lifted carry-consuming updates via `lift_body(Arch::Arm, ...)`.  The first is
`sbcs x4, x4, x6`, whose exact recurrence over `B = 2^64` is

```text
x4@0 + B*c2 = x4@1 + x6@2 + c1
```

The discovery facts contain that decoded equation and a zero-effect carrier
`c1 + r_borrow_in_complement = 1`.  The target is constructed from the decoded
fact and the missing carry-bound relation `c2 + r_borrow_complement = 1` as
`B*(c2 + r_borrow_complement - 1) - decoded_fact`.  The obstruction witness
has support `r_borrow_complement` with `e^T v = 1`, and the candidate has
`r^T v = 1/2^64 != 0`.  `MachineSemantics` verifies the exact linear witness
relation and records the supplied nonnegativity witness; the discovered set is
closed, minimal and has one adopted `carry_bound` relationship.  The report
also records the zero-effect `NotSelected`, the false `0 <= c2 <= 0`
`FalseUnderFacts` refusal, the missing-witness `NeedsNonnegativityWitness`
refusal and the degenerate `InvalidCandidate` refusal.  Exact output and
digests are in `research/experiments/xcii713/rust-demo.txt` (`report_canonical_sha256=736d355a351c7548bef4771a132b37b098e95fb218c4b6d3b13d96265f4eca44`).

## 2. Canonical relational form and emission pre-flight

New `src/tools/arith_derive/relational_canonical.rs` (exported additively from
`src/tools/arith_derive/mod.rs`):

- `CanonicalRelationSet::canonical` validates, sorts by stable render and
  deduplicates a typed relation set; `validate_canonical` strictly refuses
  non-canonical order or duplicates (`NotCanonicalRelations`), empty sets and
  relational-IR validation errors; `render` and SHA-256 `fingerprint` are
  deterministic.  `lowered_equations` lowers in canonical order.
- `CanonicalTransitionForm::from_steps` normalises the decoded schedule
  (`schedule::normalise_schedule`) and composes certified transitions
  (`state_transition::compose_transitions`); `validate_against` refuses a
  mismatched form (`MismatchedTransition`) and `validate_reordering` refuses a
  dependency-violating reorder (`Reordering`).  `render`/`fingerprint` use the
  canonical transition certificate (not input-only alias spellings), so the
  four independent decoded x86 dev-corpus loads in a different order and in
  width-alias spellings share one canonical fingerprint.
- `carry_relation_from_step_equation` lowers a lifted `StepEquation` with a
  carry output to a canonical `CarryRecurrence`; a consuming equation without a
  carry output is refused `UnsupportedStepEquation`.
- `emit_preflight` builds the combined `CanonicalEmissionForm` and refuses a
  mismatched caller-supplied expected fingerprint (`MismatchedEmission`) without
  modifying any emitted bytes.

### Exact named blocker for production emit wiring

`canonical-relational-preflight-unsupported-route-subset`: there is no sound
total canonicalisation from proof-script emitted answers / full decoded routes
into `state_transition` + `relational_ir`.  `state_transition::compose_transitions`
supports only the x86 certified subset (zeroing, register copy, carry shift,
accumulate, self-borrow materialisation, immediate pointer advance, memory
load/store/accumulate) and refuses ARM, `mul`/`imul`/`div`/`idiv`, control flow
and unmodelled mnemonics (`src/tools/arith_derive/state_transition.rs`); and
`relational_ir` has no instruction-to-relation lowering for the remaining
instructions.  A fail-closed pre-flight on existing production routes would
reject existing answers, while an advisory check is not a gate.  Therefore no
production route was wired; all emitted answers remain byte-identical (below).

## 3. Tests added / updated

`tests/xcii713_carry_bound_canonical.rs` (5 tests):

1. `obstruction_witness_selects_the_concrete_decoded_carry_bound`
2. `false_and_unverified_carry_bounds_are_rejected`
3. `canonical_transition_form_is_schedule_and_alias_invariant`
4. `canonical_relation_set_and_reordering_refusals_are_typed`
5. `deterministic_carry_bound_report_and_digest`

`tests/obstruction_relationships.rs` updates its `VerificationEvidence` render
helper for the new typed certificate variant; all 14 pre-existing tests pass
unchanged.  Report tests: `research/experiments/xcii713/test_report.py` (5
tests) and `tests/test_xcii713_report.py` (2 suite-level tests).

Focused tests (6G cap):

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii713/sessions.jsonl \
    tools/cap_cargo.sh --timeout 1200 6G -- cargo test --offline \
    --test obstruction_relationships --test state_transition --test relational_ct \
    --test required_relationships --test xcii713_carry_bound_canonical
running 14 tests
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
running 6 tests
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
running 6 tests
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
running 2 tests
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
running 5 tests
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
cap.sh: group=1615556 rc=0 sampled_group_peak_rss_kb=28272 max_process_vmhwm_kb=28260 elapsed_s=0.049
```

Deterministic report check and tests:

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii713/sessions.jsonl \
    tools/cap.sh --timeout 600 6G -- python3 research/experiments/xcii713/report.py --check
report.py: check=ok demo_sha256=736d355a351c7548bef4771a132b37b098e95fb218c4b6d3b13d96265f4eca44
cap.sh: group=1615664 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.035
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii713/sessions.jsonl \
    tools/cap.sh --timeout 600 6G -- python3 research/experiments/xcii713/test_report.py -v
test_captured_demo_bindings_and_digest_are_valid ... ok
test_report_is_deterministic_and_matches_committed_outputs ... ok
test_reproduce_commands_are_quoted_in_readme_and_report ... ok
test_source_digests_match_committed_inputs ... ok
test_tampered_demo_is_refused ... ok
----------------------------------------------------------------------
Ran 5 tests in 0.001s
OK
cap.sh: group=1615710 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.038
```

## 4. Resource record, proof lock and exposure

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          39          67           0          18          85
Swap:            125          38          87
$ df -h .
/dev/nvme0n1p1  1.3T  1.2T  112G  92% /mnt/1tb_kingston
$ python3 tools/proof_access.py status
  "locked": true,
      "locked": true,
      "mode": "0000",
      "path": ".bench/s2n-bignum/arm/proofs"
      "locked": true,
      "mode": "0000",
      "path": ".bench/s2n-bignum/x86/proofs"
      "locked": true,
      "mode": "0000",
      "path": ".bench/ml_files"
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

No human proof file or locked path was opened.  All cargo/release/census/Python
suite commands ran through `tools/cap_cargo.sh` or `tools/cap.sh` at 6G, one at a
time, ledger `.bench/xcii713/sessions.jsonl`; no cap or timeout fired.  The first
full Rust suite run failed only `evidence_lifecycle::regenerated_dimensions_reproduce_the_hand_guided_row`
because the emitter source identity changed before the census/evidence refresh
(the same pre-refresh failure recorded for XCII.712); the corrected rerun after
the sanctioned refresh is below.

## 5. Refreeze, identity and derived outputs

Release build (6G cap; before/after):

```text
$ sha256sum target/release/emit target/release/emit_x86 Cargo.lock
a95dc3b7a614a8b418d0fdab52e191967762335e0ab3421cb1fc34d46bbaed1e  target/release/emit
a7a5a772ccae9a99064253ca9368629a1e5c6e27caf3a0692892124a9817ce41  target/release/emit_x86
1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1  Cargo.lock
6156360 target/release/emit
6303128 target/release/emit_x86
$ ... tools/cap.sh --timeout 3600 6G -- cargo build --release --offline
    Finished `release` profile [optimized] target(s) in 1m 14s
cap.sh: group=1575299 rc=0 sampled_group_peak_rss_kb=3083872 max_process_vmhwm_kb=2342992 elapsed_s=74.676
$ sha256sum target/release/emit target/release/emit_x86 Cargo.lock
f5ea0e98d8c980418b81a04cc8bdf3bc8ac384417a7b7dd5363fa78d4a1408b4  target/release/emit
e439ca652fa1d71f4ba1a976a57e1da630d2f7970990b3fe4b77262777d897c8  target/release/emit_x86
1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1  Cargo.lock
6159336 target/release/emit
6306104 target/release/emit_x86
2392 Cargo.lock
```

Deterministic double freeze, artifact store/verify:

```text
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/freeze_sealed_engine.py --out .bench/xcii713/frozen_run1.json
freeze_sealed_engine: wrote .bench/xcii713/frozen_run1.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/freeze_sealed_engine.py --out .bench/xcii713/frozen_run2.json
freeze_sealed_engine: wrote .bench/xcii713/frozen_run2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ cmp .bench/xcii713/frozen_run1.json .bench/xcii713/frozen_run2.json && echo byte_identical=yes
byte_identical=yes
$ sha256sum .bench/xcii713/frozen_run1.json .bench/xcii713/frozen_run2.json research/sealed/frozen.json
e19482749d98aaa63d82723fd0c118ef0d1cdb5a023c61d693fc2512d2c0ff86  .bench/xcii713/frozen_run1.json
e19482749d98aaa63d82723fd0c118ef0d1cdb5a023c61d693fc2512d2c0ff86  .bench/xcii713/frozen_run2.json
e19482749d98aaa63d82723fd0c118ef0d1cdb5a023c61d693fc2512d2c0ff86  research/sealed/frozen.json
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/frozen_artifact.py store --manifest research/sealed/frozen.json
store: emit digest=f5ea0e98d8c980418b81a04cc8bdf3bc8ac384417a7b7dd5363fa78d4a1408b4 uncompressed=6159336 stored=1774216 path=research/sealed/artifacts/sha256/f5ea0e98d8c980418b81a04cc8bdf3bc8ac384417a7b7dd5363fa78d4a1408b4.xz
store: emit_x86 digest=e439ca652fa1d71f4ba1a976a57e1da630d2f7970990b3fe4b77262777d897c8 uncompressed=6306104 stored=1802392 path=research/sealed/artifacts/sha256/e439ca652fa1d71f4ba1a976a57e1da630d2f7970990b3fe4b77262777d897c8.xz
store=ok stored=2 total_store_bytes=66625672 budget_bytes=20971520
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json
verify: emit ok digest=f5ea0e98d8c980418b81a04cc8bdf3bc8ac384417a7b7dd5363fa78d4a1408b4 bytes=6159336 stored=1774216 path=research/sealed/artifacts/sha256/f5ea0e98d8c980418b81a04cc8bdf3bc8ac384417a7b7dd5363fa78d4a1408b4.xz
verify: emit_x86 ok digest=e439ca652fa1d71f4ba1a976a57e1da630d2f7970990b3fe4b77262777d897c8 bytes=6306104 stored=1802392 path=research/sealed/artifacts/sha256/e439ca652fa1d71f4ba1a976a57e1da630d2f7970990b3fe4b77262777d897c8.xz
verify=ok artifacts=2 store=research/sealed/artifacts
```

Baseline cmadd unchanged, 30/30 non-regression unchanged:

```text
$ target/release/emit_x86 --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --query .bench/xcii522/cmadd.statement.txt --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o --mode answer --out .bench/xcii713/baseline_original.answer
wrote .bench/xcii713/baseline_original.answer mode=answer task=x86.bignum_cmadd.BIGNUM_CMADD_CORRECT entry=0 last=41 neg=false accumulate=[] bytes=249701
$ sha256sum .bench/xcii713/baseline_original.answer
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/xcii713/baseline_original.answer
$ ... tools/cap.sh --timeout 900 6G -- python3 .bench/xcii690/nonreg.py
name rc sha bytes MATCH
x86_madd                     rc=0 ac6c4c0ed89f6988 169177 want=ac6c4c0ed89f6988 MATCH
arm_demont_p256              rc=0 f9e95c242bebbfd6   1681 want=f9e95c242bebbfd6 MATCH
arm_demont_p256k1            rc=0 0dd3a8169b99fd28   5686 want=0dd3a8169b99fd28 MATCH
arm_demont_sm2               rc=0 43e574f701658515   1680 want=43e574f701658515 MATCH
arm_demont_p521              rc=0 eb8d0c4e6abca7f4   6614 want=eb8d0c4e6abca7f4 MATCH
x86_p256_alt                 rc=0 bd4904baaff7ae9d   2054 want=bd4904baaff7ae9d MATCH
arm_corpus_demont_n4         rc=0 0f873a8de4078e6a   8391 want=0f873a8de4078e6a MATCH
arm_corpus_demont_n5         rc=0 e958d3065c03a230   8959 want=e958d3065c03a230 MATCH
arm_corpus_demont_n6         rc=0 8a7820afc58b5680   9512 want=8a7820afc58b5680 MATCH
arm_corpus_demont_n7         rc=0 0cdda523537122f1  10070 want=0cdda523537122f1 MATCH
arm_corpus_demont_n8         rc=0 afab3a12a03112fc  10633 want=afab3a12a03112fc MATCH
arm_corpus_demont_n9         rc=0 5246160e9df83073  11191 want=5246160e9df83073 MATCH
x86_corpus_lg_n4             rc=0 1ed90f192fd86d71   2091 want=1ed90f192fd86d71 MATCH
x86_corpus_adx_n4            rc=0 c4f22d0660bce57e   2012 want=c4f22d0660bce57e MATCH
x86_corpus_sf_n4             rc=0 450fe53203317522   4077 want=450fe53203317522 MATCH
x86_corpus_lg_n5             rc=0 d270ca8c878e178c   2091 want=d270ca8c878e178c MATCH
x86_corpus_adx_n5            rc=0 c6c3322330baeb40   2012 want=c6c3322330baeb40 MATCH
x86_corpus_sf_n5             rc=0 fc4ab5ae4aad3ebf   4091 want=fc4ab5ae4aad3ebf MATCH
x86_corpus_lg_n6             rc=0 49c3f7e9f5f99df9   2091 want=49c3f7e9f5f99df9 MATCH
x86_corpus_adx_n6            rc=0 68c536dbc0f110e4   2012 want=68c536dbc0f110e4 MATCH
x86_corpus_sf_n6             rc=0 8426154ce5113281   4107 want=8426154ce5113281 MATCH
x86_corpus_lg_n7             rc=0 5aa5ecddf0391008   2091 want=5aa5ecddf0391008 MATCH
x86_corpus_adx_n7            rc=0 b86f3257fe8daf40   2012 want=b86f3257fe8daf40 MATCH
x86_corpus_sf_n7             rc=0 6fb07c202ff415b6   4124 want=6fb07c202ff415b6 MATCH
x86_corpus_lg_n8             rc=0 b2efd8e298b8b5dd   2091 want=b2efd8e298b8b5dd MATCH
x86_corpus_adx_n8            rc=0 583534da5ab248ee   2014 want=583534da5ab248ee MATCH
x86_corpus_sf_n8             rc=0 616961f3a1556c38   4139 want=616961f3a1556c38 MATCH
x86_corpus_lg_n9             rc=0 7310beca1acba622   2091 want=7310beca1acba622 MATCH
x86_corpus_adx_n9            rc=0 c960cedb3992e5df   2014 want=c960cedb3992e5df MATCH
x86_corpus_sf_n9             rc=0 20eb7a592667c13b   4154 want=20eb7a592667c13b MATCH
total=30 diff=0
cap.sh: group=1579248 rc=0 sampled_group_peak_rss_kb=205368 max_process_vmhwm_kb=187032 elapsed_s=5.828
```

Debug emitters and identity-only 279-row census refresh:

```text
$ ... tools/cap_cargo.sh --timeout 1800 6G -- cargo build --offline --bin emit --bin emit_x86
    Finished `dev` profile [unoptimized] target(s) in 13.17s
cc9e25a89c540f2cdeb3cbed4294a0e9ecac7c33a0c4eae17836ee391b052442  target/debug/emit
48c86f396f28ca552b159eea0b65d1326f667cb492878f8bc8e64b1c6669eff8  target/debug/emit_x86
$ ... tools/cap.sh --timeout 3600 6G -- python3 tools/emission_census.py --tasks-file .bench/xcii700/tasks.txt --spent-manifest .bench/xcii558/spent-arm-demont.json --spent-manifest research/axis-a/disclosed-development-allowlist.json --out research/axis-a/current-emission.csv
wrote research/axis-a/current-emission.csv rows=279
compiler_revision cb7d571c4d094cecbcd1075fa89ee79e36043e0e
emitter_source_sha256 84f1ef5b2ef673146274bec003fe4a28144f03244cb7c6535fcd81aecb5e63b1
cap.sh: group=1579535 rc=0 sampled_group_peak_rss_kb=335668 max_process_vmhwm_kb=190476 elapsed_s=244.181
$ python3 .bench/xcii713/compare_census.py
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
```

Derived checks:

```text
$ ... python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 279
  changed 0
  emitter_source_sha256 84f1ef5b2ef673146274bec003fe4a28144f03244cb7c6535fcd81aecb5e63b1
$ ... python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 279
dimensions_checked 2511
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
$ ... python3 tools/current_evidence.py --check
BASE_ROWS 279
EVENTS_APPLIED 165
REJECTIONS 0
ACCEPTED_TASKS 279
RESOLVED_IDENTITIES 279
MISSING 0
$ ... sh tools/provenance_profiles.sh --check
OK: inference_profiles is fresh (29 measured, 249 unmeasured, 278 accepted)
$ ... python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (23372 bytes), research/dashboard.json (41051 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
$ ... python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
$ python3 tools/arith_boundary.py --check
arith_boundary: baseline proof_string_blocks=82 proof_string_bytes=385893 emit_lines=44357 emit_bytes=2017370 delta_lines=0 delta_bytes=0
arith_boundary: refusals=0
arith_boundary: check=ok
$ python3 research/experiments/xcii708/report.py
report: wrote /mnt/1tb_kingston/Tekmerion/research/experiments/xcii708/report.json /mnt/1tb_kingston/Tekmerion/research/experiments/xcii708/report.md
report: OK /mnt/1tb_kingston/Tekmerion/research/experiments/xcii708/report.json /mnt/1tb_kingston/Tekmerion/research/experiments/xcii708/report.md
```

## 6. Full suite, clippy, Python suite

```text
$ ... tools/cap_cargo.sh --timeout 1800 6G -- cargo test --offline --no-fail-fast
rc=0
suites=206 passed=2602 failed=0 ignored=9
cap.sh: group=1586849 rc=0 sampled_group_peak_rss_kb=528788 max_process_vmhwm_kb=490304 elapsed_s=54.881
$ ... tools/cap_cargo.sh --timeout 1800 6G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized] target(s) in 0.06s
cap.sh: group=1615471 rc=0 sampled_group_peak_rss_kb=78248 max_process_vmhwm_kb=54968 elapsed_s=0.113
$ ... tools/cap.sh --timeout 1800 6G -- python3 -m unittest discover -s tests -p 'test_*.py'
Ran 201 tests in 22.292s
OK (skipped=1)
cap.sh: group=1608435 rc=0 sampled_group_peak_rss_kb=251808 max_process_vmhwm_kb=235680 elapsed_s=22.354
```

Disclosed pre-refresh marginal-cost drift (same class as the XCII.690 base
issue): at the start of the Python suite, `tools/marginal_cost.py --check`
reported drift on `research/axis-a/marginal-cost.{json,md}` because the
committed XCII.712 receipt digest in HEAD differed from the committed
marginal-cost snapshot; the sanctioned tool was run to refresh those derived
outputs (`marginal_cost: check=ok`).  The post-commit refresh for this task is
run separately after committing this receipt, as required.

## 7. Changed files

- `src/tools/arith_derive/relationship_discovery.rs` (58,195 B; carry-bound
  candidate/class, supplied nonnegativity witnesses, typed certificate and
  `CertifiedCarryBound` evidence; 8aa0a3520b4c48478adce3ff5f85501f8547469bc226fa3707b7ec102568f5d5)
- `src/tools/arith_derive/relational_canonical.rs` (new, 16,532 B;
  e1cdcb9f04407f2e52791d73eba15991e756b8eba55afa3c3052b572785929d6)
- `src/tools/arith_derive/mod.rs` (21,136 B; additive module/exports;
  768e795bfd18545029b66b7f86a99c809da448ab9bf9e622e3dc699cf665e31e)
- `tests/xcii713_carry_bound_canonical.rs` (new, 31,963 B;
  51ee91578b764bad4493cb54d2f8948bc6515d322bf67737e14e77f7bbd78652)
- `tests/obstruction_relationships.rs` (certificate render arm; 3295b60464699e709d3a3456606157df0f70843e2d9198b67344b39c32c99d25)
- `tests/test_xcii713_report.py` (new suite-level report test; add35bb7153a14191ac484804eb4338ddc4b6308d8f58e1e9e779af20d97eb18)
- `research/experiments/xcii713/` (README, report.py, test_report.py,
  rust-demo.txt, report.json, report.md)
- `research/sealed/frozen.json` and the two new additive `.xz` artifacts
  (`f5ea0e98…xz` 1,774,216 B; `e439ca65…xz` 1,802,392 B)
- `research/axis-a/current-emission.csv` (identity-only refresh),
  `research/axis-a/marginal-cost.{json,md}` (sanctioned refresh),
  `research/experiments/xcii708/report.{json,md}`
  (`research/axis-a/evidence-dimensions.csv` was refreshed through its
  sanctioned tool with `rows 279 changed 0`, so it is unchanged)
- `research/DASHBOARD.md`, `research/dashboard.json`, `research/CLAIMS.md`
- `TODO.md` (T11.113.5 marked done with receipt pointer and named blocker)
- `research/receipts/xcii713-carry-bound-canonical-relational.md` (this receipt)

All changed/new evidence blobs are below 8,388,608 B.  Staged changed-file blob
check (25 files):

```text
staged_changed_files 25
over_limit 0
1897438 TODO.md
1802392 research/sealed/artifacts/sha256/e439ca652fa1d71f4ba1a976a57e1da630d2f7970990b3fe4b77262777d897c8.xz
1774216 research/sealed/artifacts/sha256/f5ea0e98d8c980418b81a04cc8bdf3bc8ac384417a7b7dd5363fa78d4a1408b4.xz
469391 research/axis-a/marginal-cost.json
208404 research/axis-a/current-emission.csv
58195 src/tools/arith_derive/relationship_discovery.rs
53567 research/CLAIMS.md
42667 research/axis-a/marginal-cost.md
41051 research/dashboard.json
34879 tests/obstruction_relationships.rs
31963 tests/xcii713_carry_bound_canonical.rs
24355 research/receipts/xcii713-carry-bound-canonical-relational.md
23372 research/DASHBOARD.md
22136 src/tools/arith_derive/mod.rs
19633 research/experiments/xcii708/report.json
```

## 8. Limits and honesty notes

- The carry-bound instance is a concrete decoded private dev-corpus slice
  (`bignum_demont_dev_n4`); it is not a benchmark coverage row.  The
  nonnegativity of the complement residue is an explicitly supplied semantic
  invariant (the 64-bit subtract borrow is 0 or 1), never inferred from syntax
  or linear facts.  The linear certificate verifies only the exact witness
  equality; the typed `CertifiedCarryBound` records both parts separately.
- `Bounds` remains refused as `NeedsNonnegativityWitness`; only the new explicit
  `CarryBound` candidate with a supplied witness can be certified.  No existing
  discovery output or digest changed (all 14 XCII.687 tests pass with the same
  demo digest).
- The canonical relational pre-flight is a typed API on decoded slices, not a
  production emit route.  Production emit wiring is blocked by the exact named
  blocker above; no emitted bytes changed (cmadd `316f7887…`/249,701 B and
  30/30 regression `diff=0`).
- No coverage, synthesis, kernel-proof, admission or official-evaluator claim
  is made; no reserve was spent and no human proof was read.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=46 elapsed_s=808.605 max_session_s=244.181 nonzero_rc=9
<!-- END TEKMERION_HARNESS_SESSIONS -->
