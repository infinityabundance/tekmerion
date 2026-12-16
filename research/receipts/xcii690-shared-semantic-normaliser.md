# XCII.690 — shared decoded semantic normaliser and certified state-transition calculus (T11.111.5)

- **Date:** 2026-12-16
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Base:** `ebf2cc3e89ba966c3c9005c1fef40b45fed2a3f5` (`staging`)
- **Deliverable:** extract the common decoded order/state machinery behind the `cmadd` and `madd` schedule-robustness results into a reusable proof-producing semantic normaliser, and specify a certified state-transition calculus `S_{i+1} = F(S_i, I_i)` with per-transition certified relationships, proof obligations and typed refusals.
- **Result in one line:** new `src/tools/arith_derive/state_transition.rs` implements the typed state atoms/roles, decoded operations/effects, per-transition certified relations with discharged obligations, a deterministic composition certificate and typed fail-closed refusals; the live madd path (`src/tools/emit.rs`) and cmadd path (`src/tools/arith_derive/cmadd.rs`) now call the shared operators (`decode_general_register_operand`, `decode_zeroing_step`), emitted bytes are unchanged (cmadd sha256 `316f7887…` 249,701 B, madd sha256 `ac6c4c0e…` 169,177 B), the 30-emission baseline is `total=30 diff=0`, full Rust suite `passed=2529 failed=0`, clippy and the 117-test Python suite are green.

No commit, push, tag, merge, branch switch or publish was performed. `TODO.md`, `research/decisions/**`, historical receipts, historical experiment directories, `research/axis-a/coverage.csv`, canonical coverage cells, `README.md`, `CHANGELOG.md` and the locked proof tree were not edited. Scratch is under the git-ignored `.bench/xcii690/**`.

## 0. Resource record and limits

`sh tools/mem_guard.sh --cap 6G` before the heavy runs:

```text
mem_guard: available_gb=31 full_avg10=0.20 class=custom class_cap_gb=6 recommended_gb=10 chosen_gb=6 verdict=allow reason=ok
               total        used        free      shared  buff/cache   available
Mem:             125          94          17           0          15          32
Swap:            125         125           0
```

Every cargo/python-heavy command ran through `tools/cap.sh --timeout <secs> 6G -- <cmd>` with `TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii690/sessions.jsonl` and `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0` for cargo. No memory cap fired; every capped run completed under the 6G limit. Non-zero capped runs were my own compile/test fixture errors (4 × rc=101), one cargo-argument typo and one stale construction-record check (rc=1), and one Python failure caused by pre-existing drift in `research/axis-a/marginal-cost.*` at the base commit (see §7); all were corrected and re-ran green. No HOL proof build was run. The proof tree stayed locked (mode `000`; not opened) and `research/axis-a/proof-consultations.jsonl` stayed 0 lines.

## 1. Design: certified state-transition calculus

New `src/tools/arith_derive/state_transition.rs` (wired in `src/tools/arith_derive/mod.rs` as `mod state_transition;` plus additive exports) models

```text
S_{i+1} = F(S_i, I_i)
```

with typed data and fail-closed decoding:

- **Typed state atoms and roles:** `StateAtom::{Register(String), CarryFlag, Memory(String)}`; `StateRole::{Register, Accumulator, Limb, Residue, Borrow, Pointer, CarryFlag, Memory}` with stable tokens.
- **Typed decoded operands/operations:** `DecodedOperand::{Register, Immediate, Memory}`; `DecodedOperation::{ZeroRegister, RegisterCopy, CarryShift, Accumulate, BorrowMaterialise, PointerAdvance, MemoryAccumulate, MemoryStore, MemoryLoad}`.
- **Per-transition certified relations:** `TransitionRelation::{RegisterCopy, Zeroing, CarryShift, Accumulate, BorrowMaterialise, PointerAdvance, MemoryAccumulate, MemoryStore, MemoryLoad}`. Each relation has:
  - a certified mathematical `law()` and explicit frame statement ("every other state atom framed");
  - typed `reads()`/`writes()` atom sets;
  - proof-obligation classes aligned with `schedule::ScheduleObligationClass` (`RegisterReadWrite`, `RegisterWriteWrite`, `FlagOrCarry`, `MemoryAliasing`);
  - effect cross-checking against `derive::instruction_effects` (written registers, flag write, memory write); any disagreement is `TransitionRefusal::EffectRelationMismatch`.
- **Typed refusals:** `TransitionRefusal::{UnsupportedArchitecture, UnsupportedSemantics, AmbiguousOperand, AmbiguousZeroing, NonLinearTerm, EffectRelationMismatch, ControlFlow}` with `class()` mapping to `ScheduleObligationClass::{UnsupportedSemantics, ControlFlow}`. Nonlinear instructions (`mul`/`imul`/`div`/`idiv`) are explicitly refused as `NonLinearTerm` — never silently dropped or approximated; unknown/control-flow/ambiguous steps also refuse the whole composition.
- **Shared decoded operators:**
  - `decode_zeroing_step(&Step) -> Result<Option<ZeroingEffect>, TransitionRefusal>` recognises both `xor r,r` (`ZeroingIdiom::SelfXor`, flags written/cleared) and `mov/movq r, 0` with any all-zero decimal/hex literal (`ZeroingIdiom::MoveZero`, no flag write), canonicalises x86 register aliases, returns `Ok(None)` for non-zeroing xor/mov, and returns typed `AmbiguousZeroing` for malformed operands/arity.
  - `decode_general_register_operand(&str) -> Option<String>` shares the decoded-register predicate and canonical name; `decode_register_copy_step` decodes pure register copies with typed `AmbiguousOperand` refusal.
  - `decode_step_transition(arch, step)` decodes one x86 step into a `CertifiedTransition` with obligations.
- **Composition/normalisation entry point:** `compose_transitions(arch, &[Step]) -> Result<TransitionCertificate, TransitionRefusal>` decodes every step, records per-transition discharged obligations, records cross-transition ordered RAW/WAW/WAR obligations (classified as register read/write, write/write, flag/carry or memory), advances a symbolic `BTreeMap<StateAtom, SymbolicTerm>` state (linear `Initial`/`Zero`/`Constant`/`Add`/`Sub`/`CarryOut` terms), and returns a deterministic certificate with `render()` and 64-bit FNV-1a `fingerprint()`. Equal inputs produce equal certificates and fingerprints.

**Scope honesty:** this is a decoded-transition certificate for the supported instruction subset above. It is not a general translation validator, does not validate arbitrary programs or arbitrary translations, and makes no coverage or synthesis claim.

## 2. Real shared call sites (madd and cmadd)

New shared operators are used in live emitter code, not tests only:

- **madd path — `src/tools/emit.rs`:**
  - `is_register_copy_step` (line 13841): operands now decoded through `arith_derive::decode_general_register_operand(op)` (same `derive::is_general_register` acceptance and `mov` two-register shape, fail closed).
  - `delayed_prologue_zeroing_xor` (line 14065): the self-`xor` detector now calls `arith_derive::decode_zeroing_step(step)` and accepts only `ZeroingIdiom::SelfXor`.
  - `branch_zero_order` (line 14092): the self-`xor` token now comes from `arith_derive::decode_zeroing_step(step)` filtered to `ZeroingIdiom::SelfXor`, using `target_operand` exactly as before.
- **cmadd path — `src/tools/arith_derive/cmadd.rs`:**
  - `cmadd_classify_preamble` (line 530): the preamble zeroing role (`ZeroH`) now comes from `state_transition::decode_zeroing_step(step)`; it accepts both the `xor h,h` and `mov/movq h,0` idioms without a second hand-written decoder, and compares the canonical target against the decoded accumulator role `registers.h`. Malformed candidates fail closed through the existing role refusal. The old private `cmadd_op_is_zero` helper was removed.

Behaviour on all existing inputs is byte-for-byte identical (below). Ambiguous/unmodelled inputs fail closed.

## 3. Byte identity and 30-emission baseline

Debug emitters rebuilt from the current source under the 6G cap (`cargo build --offline --bin emit --bin emit_x86`):

```text
58c910186202f52455affbe98a76e527404d1fe44515673827fbee0b67490e7d  target/debug/emit
82ebcc8ff06a0ac53a2f5f824b23f65a1ed39a554e2f79e3bc018c6ba8cd6485  target/debug/emit_x86
```

`cmadd` emission (current debug emitter, committed object/query):

```console
$ target/debug/emit_x86 --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --mode answer --out .bench/xcii690/x86_cmadd.answer --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o --query .bench/xcii449/cmadd.query
...
ROUTE_REASON reason=cmadd-principal-answer bytes=218680
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=218680 outer_composed=false summed=[]
wrote .bench/xcii690/x86_cmadd.answer mode=answer task=x86.bignum_cmadd.BIGNUM_CMADD_CORRECT entry=0 last=41 neg=false accumulate=[] bytes=249701
cap.sh: group=3638311 rc=0 sampled_group_peak_rss_kb=144036 max_process_vmhwm_kb=145044 elapsed_s=0.856
$ sha256sum .bench/xcii690/x86_cmadd.answer research/axis-a/observations/x86__bignum_cmadd__BIGNUM_CMADD_CORRECT/answer.fed
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/xcii690/x86_cmadd.answer
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  research/axis-a/observations/x86__bignum_cmadd__BIGNUM_CMADD_CORRECT/answer.fed
$ wc -c .bench/xcii690/x86_cmadd.answer
249701 .bench/xcii690/x86_cmadd.answer
$ cmp .bench/xcii690/x86_cmadd.answer research/axis-a/observations/x86__bignum_cmadd__BIGNUM_CMADD_CORRECT/answer.fed && echo byte_identical_cmadd
byte_identical_cmadd
```

30-emission baseline regression (`.bench/xcii690/nonreg.py`, same baseline as XCII.589/XCII.681/XCII.689):

```console
$ python3 .bench/xcii690/nonreg.py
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
cap.sh: group=3638360 rc=0 sampled_group_peak_rss_kb=196352 max_process_vmhwm_kb=177316 elapsed_s=5.836
```

## 4. Census and derived-artifact refresh

Current-emission census refresh for the 279 current tasks (identity columns only), under the 6G cap:

```console
$ python3 tools/emission_census.py --tasks-file .bench/xcii690/tasks.txt --spent-manifest .bench/xcii558/spent-arm-demont.json --spent-manifest research/axis-a/disclosed-development-allowlist.json --out research/axis-a/current-emission.csv
wrote research/axis-a/current-emission.csv rows=279
compiler_revision ebf2cc3e89ba966c3c9005c1fef40b45fed2a3f5
emitter_source_sha256 d90187ba71982a8ebb2eab7304cad7fea8357b2dc6ccd9046a6e3aed84639dfa
```

Before/after census comparison (only the four identity columns moved; 279 rows, 233 yes / 46 no unchanged):

```text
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
task_same=True
emission_path_same=True
emitted_sha256_same=True
audit_sha256_same=True
matches_same=True
command_same=True
unique_after_compiler_revision ['ebf2cc3e89ba966c3c9005c1fef40b45fed2a3f5']
unique_after_emitter_source_sha256 ['d90187ba71982a8ebb2eab7304cad7fea8357b2dc6ccd9046a6e3aed84639dfa']
unique_after_emitter_sha256 ['2809c192d3fd07109baa1b0e7c444c328a81ce5773929b6b9f90ee16c15c937a', 'df4ee4f00744d25d6a8a2589013629bad05c25d8706255bc9034cdf3c257e178']
unique_after_emitter_bytes_sha256 ['2809c192d3fd07109baa1b0e7c444c328a81ce5773929b6b9f90ee16c15c937a', 'df4ee4f00744d25d6a8a2589013629bad05c25d8706255bc9034cdf3c257e178']
x86.bignum_cmadd.BIGNUM_CMADD_CORRECT emitted=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 audit=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 matches=yes
x86.bignum_madd.BIGNUM_MADD_CORRECT emitted=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927 audit=1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278 matches=no
```

Construction-record source-hash refresh: because `src/tools/emit.rs` and `src/tools/arith_derive/cmadd.rs` changed, their evidence-sha bindings in six construction records (`cmadd`, and the five x86 `deamont`/`demont` p384/p256_alt records) were refreshed deterministically by `.bench/xcii690/refresh_construction_record_hashes.py` (only the `sha256` field of those changed source paths was updated; no count/inventory/decision/prose cell changed), and `hand-choices.csv` was regenerated through `evidence_dimensions._regenerate_hand_choices_ledger`. All construction-record checks pass (`construction_ok` under the 6G cap).

Derived-artifact refresh and canonical checks (all under the 6G cap, rc=0):

```console
$ python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 279
  changed 0
  emitter_source_sha256 d90187ba71982a8ebb2eab7304cad7fea8357b2dc6ccd9046a6e3aed84639dfa
$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 279
dimensions_checked 2511
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
$ python3 tools/current_evidence.py --check
BASE_ROWS 279
EVENTS_APPLIED 165
REJECTIONS 0
ACCEPTED_TASKS 279
RESOLVED_IDENTITIES 279
MISSING 0
$ sh tools/provenance_profiles.sh --check
OK: inference_profiles is fresh (29 measured, 249 unmeasured, 278 accepted)
$ python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (23893 bytes), research/dashboard.json (40892 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
```

Coverage stays 279/898; `research/axis-a/coverage.csv` is unchanged; the census diff is identity columns only. `research/axis-a/evidence-dimensions.csv` has `changed 0`.

`tools/marginal_cost.py` was refreshed via its sanctioned tool because the committed `marginal-cost.json`/`marginal-cost.md` were already stale at base `ebf2cc3` (they did not include the preceding XCII.689 commit's committed construction-record/current-emission changes). See §7.

## 5. Tests, clippy and Python suite

Focused tests (under the 6G cap, all green):

```console
$ cargo test --offline --lib arith_derive::state_transition -- --nocapture
running 4 tests
test tools::arith_derive::state_transition::tests::composition_is_deterministic_and_records_discharged_obligations ... ok
test tools::arith_derive::state_transition::tests::zeroing_decoder_accepts_both_idioms_and_canonicalises_aliases ... ok
test tools::arith_derive::state_transition::tests::zeroing_decoder_refuses_malformed_candidates ... ok
test tools::arith_derive::state_transition::tests::composition_refuses_nonlinear_control_flow_and_unmodelled_steps ... ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 1056 filtered out; finished in 0.00s

$ cargo test --offline --test state_transition -- --nocapture
running 2 tests
test the_shared_operators_decode_the_madd_fixture_and_refuse_ambiguity ... ok
test both_zeroing_idioms_decode_identically_on_the_cmadd_preamble ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

$ cargo test --offline --test tools_arith_derive cmadd -- --nocapture
running 9 tests
test the_typed_cmadd_operators_reproduce_the_committed_answer ... ok
test xcii665_cmadd_late_adc_preserves_destination_limb_steps ... ok
test the_cmadd_code_span_bound_follows_the_decoded_statement_span ... ok
test the_cmadd_register_roles_and_expansion_refuse_ambiguous_or_missing_roles ... ok
test the_cmadd_register_roles_decode_from_the_original_and_xcii655_permuted_objects ... ok
test the_live_cmadd_route_sums_both_phases_through_the_verified_stored_limb_front ... ok
test xcii663_cmadd_order_roles_decode_zeroing_and_reordered_objects ... ok
test the_cmadd_route_refuses_a_token_only_or_perturbed_typed_closure ... ok
test xcii655_cmadd_register_permutations_emit_with_their_decoded_roles ... ok
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.23s

$ cargo test --offline --test tools_emit -- --nocapture
running 18 tests
... (all 18 passed)
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.21s
```

Clippy (`-D warnings`, under the 6G cap):

```console
$ cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.02s
cap.sh: group=3666663 rc=0 sampled_group_peak_rss_kb=72164 max_process_vmhwm_kb=50556 elapsed_s=0.070
```

Full default parallel Rust suite (`cargo test --offline --no-fail-fast`, no `--test-threads=1`, under the 6G cap):

```console
$ cargo test --offline --no-fail-fast
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.03s
cap.sh: group=3646263 rc=0 sampled_group_peak_rss_kb=4578012 max_process_vmhwm_kb=2327640 elapsed_s=91.705
```

Aggregated from `.bench/xcii690/fulltest.log`: `targets=204 passed=2529 failed=0 ignored=9`.

Python suite (under the 6G cap):

```console
$ python3 -m unittest discover -s tests -p 'test_*.py'
...
----------------------------------------------------------------------
Ran 117 tests in 17.109s

OK
cap.sh: group=3674122 rc=0 sampled_group_peak_rss_kb=191876 max_process_vmhwm_kb=233852 elapsed_s=17.164
```

## 6. Changed files

- `src/tools/arith_derive/state_transition.rs` (new): typed state atoms/roles, decoded operations/effects, certified relations, proof obligations/discharge, deterministic composition certificate, shared zeroing/register-copy/operand decoders, typed refusals and module tests.
- `src/tools/arith_derive/mod.rs`: wires `mod state_transition;` and additive exports.
- `src/tools/emit.rs`: madd `is_register_copy_step`, `delayed_prologue_zeroing_xor` and `branch_zero_order` call the shared decoded operators.
- `src/tools/arith_derive/cmadd.rs`: `cmadd_classify_preamble` zeroing role calls the shared `decode_zeroing_step`; obsolete local zero predicate removed.
- `tests/state_transition.rs` (new): integration tests on both madd and cmadd fixtures covering both zeroing idioms and typed refusals.
- `research/axis-a/current-emission.csv`: regenerated identity columns through `tools/emission_census.py`.
- `research/axis-a/construction-records/*.construction.json` (6 records) and `hand-choices.csv`: source evidence sha256 refreshed for changed `emit.rs`/`cmadd.rs`, ledger regenerated deterministically.
- `research/axis-a/marginal-cost.json`, `research/axis-a/marginal-cost.md`: refreshed through `tools/marginal_cost.py` (pre-existing base staleness, see §7).
- `research/CLAIMS.md`, `research/DASHBOARD.md`, `research/dashboard.json`: regenerated through `tools/research_dashboard.py`.
- `research/receipts/xcii690-shared-semantic-normaliser.md`: this receipt.

Final `git --no-optional-locks status --short` at receipt time:

```text
 M research/CLAIMS.md
 M research/DASHBOARD.md
 M research/axis-a/construction-records/hand-choices.csv
 M research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json
 M research/axis-a/construction-records/x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT.construction.json
 M research/axis-a/construction-records/x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT.construction.json
 M research/axis-a/construction-records/x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT.construction.json
 M research/axis-a/construction-records/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.construction.json
 M research/axis-a/construction-records/x86.bignum_demont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT.construction.json
 M research/axis-a/current-emission.csv
 M research/axis-a/marginal-cost.json
 M research/axis-a/marginal-cost.md
 M research/dashboard.json
 M src/tools/arith_derive/cmadd.rs
 M src/tools/arith_derive/mod.rs
 M src/tools/emit.rs
?? research/receipts/xcii690-shared-semantic-normaliser.md
?? src/tools/arith_derive/state_transition.rs
?? tests/state_transition.rs
```

## 7. Honesty notes and limits

- This is a **decoded-transition certificate** for the supported instruction subset (zeroing idioms, register copy, carry shift, accumulate, self-borrow materialisation, immediate pointer advance, memory load/store/accumulate), not a general translation validator. Nonlinear operations are refused (`NonLinearTerm`) rather than dropped, approximated or guessed; unsupported/control-flow/ambiguous steps refuse the whole composition with typed errors. No coverage, synthesis or general-translation-validator claim is made.
- The shared component is genuinely live in both arithmetic families: the madd predicates and the cmadd preamble classifier call `state_transition`'s decoded operators; emitted answers and the committed baseline are byte-identical.
- **Pre-existing base issue disclosed:** at base `ebf2cc3`, `python3 -m unittest discover -s tests -p 'test_*.py'` failed `tests/test_marginal_cost.py::RepoArtifactTests::test_committed_artifacts_are_fresh_and_deterministic` because the committed `research/axis-a/marginal-cost.json` and `.md` did not reflect the construction-record/current-emission changes already committed in `ebf2cc3` (the XCII.689 commit did not refresh those two derived outputs). I refreshed them through the sanctioned `python3 tools/marginal_cost.py` tool (which reads committed `HEAD` blobs) and `--check` now reports `check=ok`; no hand edit was made to those files and no coverage/evidence ledger cell was changed by this refresh.
- The Python suite and full Rust suite are green on the working tree; no commit/push/tag/merge/branch switch/publish was performed.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=43 elapsed_s=675.414 max_session_s=244.255 nonzero_rc=7
<!-- END TEKMERION_HARNESS_SESSIONS -->
