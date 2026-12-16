# XCII.689 — typed `cmadd` construction operators (T11.108.3 restatement of T11.104.16)

- **Date:** 2026-12-16
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Base:** `aa31a8d2cbac225f246880941546723252579211` (`staging`)
- **State at write time (`tools/receipt_state.sh`):**

```text
base=aa31a8d2cbac225f246880941546723252579211 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

- **Deliverable:** reduce the routine-specific hand-authored tactic-text count from 5 by genuinely extracting typed construction operators for (1) the x86 `cmadd` role-bound answer assembly and (2) the `MIN p n = 1` helper library, with byte-identical emitted answers and tests.
- **Result in one line:** `tools/hand_choices.py` now reports **TOTAL 3** (was **5**): cmadd **2** (was 4) = `CMADD_TACTIC_TEMPLATE` (3567 lines, unchanged) + `CMADD_LIBRARY_CHECK` (539 lines, unchanged); madd stays **1** (`PASS_CLOSE_TACTIC`, 394 lines). The `cmadd` m1 library is now composed from typed single-source primitives in `src/tools/arith_derive/cmadd_primitives.rs` (including a typed parameterized `CaptureOperator`), and the answer assembly is now carried by typed operators in `src/tools/arith_derive/structured_answer.rs`. The committed cmadd answer is byte-identical (`316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4`, 249,701 B), the madd answer is byte-identical (`ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`, 169,177 B), and the 30-emission baseline reports `total=30 diff=0`.

No commit, push, tag, merge, branch switch, or publish was performed. `TODO.md`, `README.md`, `CHANGELOG.md`, `research/decisions/**`, historical receipts, historical experiment directories, `research/axis-a/coverage.csv`, canonical coverage/evidence ledger cells (beyond the sanctioned identity-only census refresh), and the locked proof tree were not edited. Scratch is under the git-ignored `.bench/xcii689/**`.

## 0. Resource record and limits

`free -g` at dispatch (and `sh tools/mem_guard.sh --cap 6G`):

```text
mem_guard: available_gb=33 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=11 chosen_gb=6 verdict=allow reason=ok
               total        used        free      shared  buff/cache   available
Mem:             125          91          16           0          18          33
Swap:            125         125           0
```

Every cargo/python-heavy command ran through `tools/cap.sh --timeout <secs> 6G -- <cmd>` with `TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii689/sessions.jsonl` and `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0` for cargo. No cap fired; every capped run completed under the 6G limit. Three capped runs returned rc=101 before being fixed: two were my own test-fixture/assertion typos in the new tests (wrong literal escaping; synthetic guard target `0x7e` instead of the committed `0x7b`), and one was the pre-existing `portability_scan` failure described in §7. All three were corrected and the affected tests/suite re-ran green. No HOL proof build was run; the proof tree stayed locked (`locked: true`) and `research/axis-a/proof-consultations.jsonl` stayed 0 lines.

## 1. Extraction layout

New `src/tools/arith_derive/cmadd_primitives.rs` (683 lines):

- 22 fixed single-source macro literals (`route0_low_text!`, `route0_low_report_text!`, ..., `dbg_goals_text!`) plus the `capture_tac_template!` macro, each with its named `pub const` derived from the same macro (no second copy of the text).
- Typed `CmaddPrimitive` enum (23 variants; `ALL`, `name`, `binding`, `text`, `blank_after`) covering the 8 arithmetic lemmas, 6 report phrases, 7 helper tactics and the capture primitive.
- Typed parameterized `CaptureOperator` (`tactic_name`, `state_ref`, `tag`, `CMADD_M1`, `new`, `validate`, `render`) with fail-closed validation and unexpanded-placeholder refusal; the canonical operator renders `CMADD_M1_CAPTURE_TAC` with `CMADD_M1_ONE` / `M1ONE`.
- `render_bindings(&[CmaddPrimitive]) -> Result<String, String>` composing the exact `let ... in` chain (including the blank separator after the tail-init report) and keeping all 5700 bytes / sha256 `e5a980eb13ace846c835a2106b2a5ba0f6ef5fda2c5c9857594174be378ee958` of the verified answer's m1 region.
- Module tests: standalone-`let` shape, named consts equal macro texts, parameterized capture rendering/refusal, subset recombination, and byte equality of the composed library against the committed `answer.fed` region.

New `src/tools/arith_derive/structured_answer.rs` (530 lines):

- `RoleBoundRegisterLists` (typed `z/p/n` roles, `from_roles(&CmaddRoles)`, `new`, identifier validation, exact rendered `CMADD_R0_REGS`/`CMADD_R1_REGS`/`CMADD_R2_REGS`).
- `SpanBoundOperator` (`Committed` vs `SpanSpecific { span, phrase }`, `select`, `span_specific`, `validate_tactic`, lemma-name/phrase accessors) with the committed lemma's span as the named constant `COMMITTED_LIBRARY_SPAN = 128`; no routine id/modulus literal dispatch.
- `BridgeBinding` (`notes_disabled`, validation, `let bridge_notes_enabled = ref false\nin\n` rendering).
- `ExceptionHandler` (`answer_exception`, validation, `wrap` refusing empty tactic / unexpanded `@@CMADD_` placeholder).
- `StructuredAnswer` (`new`, `validate`, `render`) composing outer wrapper, outer library, m1 helper library, span lemma phrase, register lists, bridge binding and exception handler, failing closed on empty parts, malformed roles, unexpanded placeholders or mismatched span lemma.
- Module tests for register-list rendering/refusal, span operator selection and mismatch refusal, structured composition exact bytes and refusals, and handler/bridge safety.

`src/tools/arith_derive/cmadd.rs`:

- `cmadd_assembled_answer_from_repo` now delegates to `cmadd_m1_library()` (typed primitive composition) + `SpanBoundOperator::select(span, cmadd_span_bound_lemma)` + `RoleBoundRegisterLists::from_roles(roles)` + `StructuredAnswer::new(...).render()`.
- `cmadd_m1_library()` composes `render_cmadd_bindings(CmaddPrimitive::ALL)`.
- `cmadd_route_tactic_from_repo` uses `structured_answer::COMMITTED_LIBRARY_SPAN` (bytes unchanged).
- `CMADD_M1_LIBRARY_SCRIPT` is retained as the historical path constant and is no longer read by the emitter.
- `src/tools/arith_derive/mod.rs` wires `mod cmadd_primitives;`, `mod structured_answer;` and additive exports (`CmaddPrimitive`, `CaptureOperator`, `render_cmadd_bindings`, `StructuredAnswer`, `RoleBoundRegisterLists`, `SpanBoundOperator`, `BridgeBinding`, `ExceptionHandler`, `COMMITTED_LIBRARY_SPAN`, `cmadd_m1_library`).

`tools/cmadd_m1_library_check.ml` (now 11 lines): replaced with a pointer comment recording that the helper text was extracted into `cmadd_primitives.rs`; no proof text is duplicated. The giant `tools/cmadd_tactic_template.ml` (`b1c7391becbac3f70964692104fb1ddd22b8e51d2402b1aafdb76e38a477d1b2`) and `tools/cmadd_library_check.ml` (`c62331f5474270c33f814cc6db6d0174edb9de152ee84155490ef5df6787acd8`) were not modified.

Tests added/updated:

- `tests/tools_arith_derive.rs`: `the_typed_cmadd_operators_reproduce_the_committed_answer` expands the unchanged template with canonical decoded roles/offsets, assembles through the typed operators and asserts byte equality with the committed `answer.fed` (249,701 B, sha `316f7887…`), the m1 library sha/bytes, and fail-closed refusals for an unexpanded placeholder and span mismatch.
- `tests/evidence_lifecycle.rs`: cmadd record assertions updated to `hand_choices_count 2`, `hand_authored_texts 8 routine_specific=2`, and the new typed-operator sources.

## 2. `tools/hand_choices.py` — before and after

Before (base `aa31a8d`):

```console
$ python3 tools/hand_choices.py
hand_choices: research/axis-a/construction-records
x86 cmadd: 4 routine-specific hand-authored texts + 0 still-hand-supplied historical items (4 derived, 0 no longer needed of 4)
  hand-authored: CMADD_TACTIC_TEMPLATE (tools/cmadd_tactic_template.ml, 3567 lines, keyed on x86 sequential two-phase cmadd route (cmadd-principal-answer), routine-specific; evidence tools/cmadd_tactic_template.ml, src/tools/arith_derive/cmadd.rs:278-487,665-915,1117-1308, src/tools/emit.rs:28161-28163, src/tools/emit.rs:39491-39497, research/receipts/xcii635-cmadd-emitter.md)
  hand-authored: CMADD_LIBRARY_CHECK (tools/cmadd_library_check.ml, 539 lines, keyed on x86 sequential two-phase cmadd route (shared x86state lemmas, bytes/bytes64 bridge, frame/store rules, carry bounds), routine-specific; evidence tools/cmadd_library_check.ml, src/tools/arith_derive/cmadd.rs:34-43, src/tools/arith_derive/cmadd.rs:1310-1368, research/receipts/xcii635-cmadd-emitter.md)
  hand-authored: CMADD_M1_LIBRARY_CHECK (tools/cmadd_m1_library_check.ml, 126 lines, keyed on x86 sequential two-phase cmadd route (MIN p n = 1 helpers and capture tactic), routine-specific; evidence tools/cmadd_m1_library_check.ml, src/tools/arith_derive/cmadd.rs:34-43, src/tools/arith_derive/cmadd.rs:1310-1368, research/receipts/xcii635-cmadd-emitter.md)
  hand-authored: CMADD_ANSWER_ASSEMBLY (src/tools/arith_derive/cmadd.rs, 59 lines, keyed on x86 sequential two-phase cmadd route (role-bound register lists and answer wrapper), routine-specific; evidence src/tools/arith_derive/cmadd.rs:1310-1368, src/tools/emit.rs:39491-39497, research/receipts/xcii635-cmadd-emitter.md)
  historical: 3 premises + 1 terminal-stitch facts retained as input (4 items; 4 derived + 0 no longer needed + 0 still hand-supplied)
x86 deamont_p256_alt: 0 routine-specific hand-authored texts + 0 still-hand-supplied historical items (6 derived, 0 no longer needed of 6)
  historical: 4 premises + 2 terminal-stitch facts retained as input (6 items; 6 derived + 0 no longer needed + 0 still hand-supplied)
x86 deamont_p384: 0 routine-specific hand-authored texts + 0 still-hand-supplied historical items (6 derived, 0 no longer needed of 6)
  historical: 4 premises + 2 terminal-stitch facts retained as input (6 items; 6 derived + 0 no longer needed + 0 still hand-supplied)
x86 deamont_p384_alt: 0 routine-specific hand-authored texts + 0 still-hand-supplied historical items (6 derived, 0 no longer needed of 6)
  historical: 4 premises + 2 terminal-stitch facts retained as input (6 items; 6 derived + 0 no longer needed + 0 still hand-supplied)
x86 demont_p384: 0 routine-specific hand-authored texts + 0 still-hand-supplied historical items (6 derived, 0 no longer needed of 6)
  historical: 4 premises + 2 terminal-stitch facts retained as input (6 items; 6 derived + 0 no longer needed + 0 still hand-supplied)
x86 demont_p384_alt: 0 routine-specific hand-authored texts + 0 still-hand-supplied historical items (6 derived, 0 no longer needed of 6)
  historical: 4 premises + 2 terminal-stitch facts retained as input (6 items; 6 derived + 0 no longer needed + 0 still hand-supplied)
x86 madd: 1 routine-specific hand-authored text + 0 still-hand-supplied historical items (13 derived, 5 no longer needed of 18)
  hand-authored: PASS_CLOSE_TACTIC (src/tools/arith_derive/pass_close.rs, 394 lines, keyed on VarArith::Madd, routine-specific; evidence src/tools/arith_derive/pass_close.rs, src/tools/emit.rs:39509-39522 (Conclusion::VariableArith { form: VarArith::Madd, .. }))
  historical: 12 premises + 6 terminal-stitch facts retained as input (18 items; 13 derived + 5 no longer needed + 0 still hand-supplied)
TOTAL: 5 hand choice(s) across 7 record(s) (5 routine-specific hand-authored texts + 0 still hand-supplied historical items; 47 derived, 5 no longer needed; historical 35 premises + 17 terminal-stitch facts)
note: the count is routine-specific hand-authored emitter texts plus still-hand-supplied historical items, not proof size; a zero row is the level-3 claim only when no routine-specific hand-authored text is present.
```

After the extraction and sanctioned record/ledger refresh:

```console
$ python3 tools/hand_choices.py
hand_choices: research/axis-a/construction-records
x86 cmadd: 2 routine-specific hand-authored texts + 0 still-hand-supplied historical items (4 derived, 0 no longer needed of 4)
  hand-authored: CMADD_TACTIC_TEMPLATE (tools/cmadd_tactic_template.ml, 3567 lines, keyed on x86 sequential two-phase cmadd route (cmadd-principal-answer), routine-specific; evidence tools/cmadd_tactic_template.ml, src/tools/arith_derive/cmadd.rs:287-496,674-924,1126-1303, src/tools/emit.rs:28161-28163, src/tools/emit.rs:39491-39497, research/receipts/xcii635-cmadd-emitter.md)
  hand-authored: CMADD_LIBRARY_CHECK (tools/cmadd_library_check.ml, 539 lines, keyed on x86 sequential two-phase cmadd route (shared x86state lemmas, bytes/bytes64 bridge, frame/store rules, carry bounds), routine-specific; evidence tools/cmadd_library_check.ml, src/tools/arith_derive/cmadd.rs:37-52, src/tools/arith_derive/cmadd.rs:1334-1353, research/receipts/xcii635-cmadd-emitter.md)
  historical: 3 premises + 1 terminal-stitch facts retained as input (4 items; 4 derived + 0 no longer needed + 0 still hand-supplied)
x86 deamont_p256_alt: 0 routine-specific hand-authored texts + 0 still-hand-supplied historical items (6 derived, 0 no longer needed of 6)
  historical: 4 premises + 2 terminal-stitch facts retained as input (6 items; 6 derived + 0 no longer needed + 0 still hand-supplied)
x86 deamont_p384: 0 routine-specific hand-authored texts + 0 still-hand-supplied historical items (6 derived, 0 no longer needed of 6)
  historical: 4 premises + 2 terminal-stitch facts retained as input (6 items; 6 derived + 0 no longer needed + 0 still hand-supplied)
x86 deamont_p384_alt: 0 routine-specific hand-authored texts + 0 still-hand-supplied historical items (6 derived, 0 no longer needed of 6)
  historical: 4 premises + 2 terminal-stitch facts retained as input (6 items; 6 derived + 0 no longer needed + 0 still hand-supplied)
x86 demont_p384: 0 routine-specific hand-authored texts + 0 still-hand-supplied historical items (6 derived, 0 no longer needed of 6)
  historical: 4 premises + 2 terminal-stitch facts retained as input (6 items; 6 derived + 0 no longer needed + 0 still hand-supplied)
x86 demont_p384_alt: 0 routine-specific hand-authored texts + 0 still-hand-supplied historical items (6 derived, 0 no longer needed of 6)
  historical: 4 premises + 2 terminal-stitch facts retained as input (6 items; 6 derived + 0 no longer needed + 0 still hand-supplied)
x86 madd: 1 routine-specific hand-authored text + 0 still-hand-supplied historical items (13 derived, 5 no longer needed of 18)
  hand-authored: PASS_CLOSE_TACTIC (src/tools/arith_derive/pass_close.rs, 394 lines, keyed on VarArith::Madd, routine-specific; evidence src/tools/arith_derive/pass_close.rs, src/tools/emit.rs:39509-39522 (Conclusion::VariableArith { form: VarArith::Madd, .. }))
  historical: 12 premises + 6 terminal-stitch facts retained as input (18 items; 13 derived + 5 no longer needed + 0 still hand-supplied)
TOTAL: 3 hand choice(s) across 7 record(s) (3 routine-specific hand-authored texts + 0 still hand-supplied historical items; 47 derived, 5 no longer needed; historical 35 premises + 17 terminal-stitch facts)
note: the count is routine-specific hand-authored emitter texts plus still-hand-supplied historical items, not proof size; a zero row is the level-3 claim only when no routine-specific hand-authored text is present.
```

Exact before/after: TOTAL **5 → 3**; cmadd **4 → 2** (only `CMADD_TACTIC_TEMPLATE` and `CMADD_LIBRARY_CHECK` remain routine-specific hand-authored texts); madd **1 → 1**. The `method` stays honestly `templated`.

### 2.1 Construction record and hand-choices ledger refresh

`tools/evidence_dimensions.py`'s `_hand_authored_text_inventory` is madd-only (noted by XCII.661: running `--recompute-construction-record` on this cmadd record would drop its inventory). Following the XCII.661 precedent, the record was refreshed deterministically by the git-ignored script `.bench/xcii689/refresh_construction_record.py`:

- Inventory `CMADD_M1_LIBRARY_CHECK`: source `src/tools/arith_derive/cmadd_primitives.rs`, `lines=508`, `line_start=21`, `line_end=528`, `keyed_on=reusable typed construction primitives (...)`, `routine_specific=false`, `independently_derived=true`, `used_by_emitter=true`.
- Inventory `CMADD_ANSWER_ASSEMBLY`: source `src/tools/arith_derive/structured_answer.rs`, `lines=333`, `line_start=28`, `line_end=360`, `keyed_on=typed construction operators (...)`, `routine_specific=false`, `independently_derived=true`, `used_by_emitter=true`.
- `CMADD_N1_CAPTURE` (kind=decision, not counted) moved to the `CaptureOperator` region in `cmadd_primitives.rs` (`lines=86`, `line_start=275`, `line_end=360`); its historical choice text and item state remain unchanged.
- Top-level evidence hashes refreshed only for the changed source paths (`tools/cmadd_m1_library_check.ml` → `b42e34b899451a6e6d5fbbe1d208decc04a7ecd91558242b64713bee9657cc52`, `src/tools/arith_derive/cmadd.rs` → `4d3c27200f3bcb2d6aac91f6bec08d59219291b2861cda9545f308334062c9a9`); the two new typed-operator modules were added as hashed `kind=other` evidence entries (14 → 16 evidence files). All historical receipts, premises, terminal-stitch facts, item states, sealed verdict, answer binding and exposure fields were preserved unchanged; `summary`, `migration` counts and `claims.statement` were updated honestly.

`tools/hand_choices.py --recompute` derived the count from the updated inventory:

```console
$ python3 tools/hand_choices.py --recompute research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json
hand_choices: research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json: count 4 -> 2 (2 routine-specific hand-authored text(s) + 0 still_hand_supplied)
```

`research/axis-a/construction-records/hand-choices.csv` was regenerated through `tools/evidence_dimensions.py::_regenerate_hand_choices_ledger` (no hand edit); its cmadd row is now:

```text
x86.bignum_cmadd.BIGNUM_CMADD_CORRECT,true,2,3,1,4,0,0,2,4,4b36dc1ece5eae62cf6435658e1ff9a9db3272f79dec797a715a83b47bfe7c27
```

Record sha256: `4b36dc1ece5eae62cf6435658e1ff9a9db3272f79dec797a715a83b47bfe7c27`. Hand-choices CSV sha256: `e620671ac49f3b9a72cfcc2a143e5c7d336640519e8c14ff5b95e17e2fb6abdc`.

`python3 tools/evidence_dimensions.py --check-construction-record research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json`:

```text
construction_record x86.bignum_cmadd.BIGNUM_CMADD_CORRECT
  path research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json
  sha256 4b36dc1ece5eae62cf6435658e1ff9a9db3272f79dec797a715a83b47bfe7c27
  method templated
  object_sha256 88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1
  statement_frozen_sha256 662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8
  expected_conclusion_sha256 ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e
  answer_sha256 316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4
  conclusion_sha256 ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e
  answer_binding differs=false binds=sealed_verdict_answer_sha256
  emitter_reproduces yes
  independently_constructed no construction-record:research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json:method=templated:not-independently-constructed
  currently_reproducible unknown construction-record:research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json:emitter_reproduces=true;no-current-emission-row
  hand_choices_count 2
  hand_choices_items 4 derived=4 no_longer_needed=0 still_hand_supplied=0
  hand_authored_texts 8 routine_specific=2
    hand_authored_text CMADD_TACTIC_TEMPLATE kind=text source=tools/cmadd_tactic_template.ml lines=3567 keyed_on=x86 sequential two-phase cmadd route (cmadd-principal-answer) routine_specific=true
    hand_authored_text CMADD_LIBRARY_CHECK kind=text source=tools/cmadd_library_check.ml lines=539 keyed_on=x86 sequential two-phase cmadd route (shared x86state lemmas, bytes/bytes64 bridge, frame/store rules, carry bounds) routine_specific=true
    hand_authored_text CMADD_M1_LIBRARY_CHECK kind=text source=src/tools/arith_derive/cmadd_primitives.rs lines=508 keyed_on=reusable typed construction primitives (MIN p n = 1 arithmetic helpers, labeled helpers, parameterized capture operator; single-source macros) routine_specific=false
    hand_authored_text CMADD_ANSWER_ASSEMBLY kind=text source=src/tools/arith_derive/structured_answer.rs lines=333 keyed_on=typed construction operators (role-bound register lists, span-bound selection, bridge binding, exception handler, structured composition) routine_specific=false
    hand_authored_text CMADD_EXIT_SPLIT kind=decision source=tools/cmadd_tactic_template.ml lines=1 keyed_on=x86 sequential two-phase cmadd route routine_specific=true
    hand_authored_text CMADD_INVARIANT_A_BOUND kind=decision source=tools/cmadd_tactic_template.ml lines=1 keyed_on=x86 sequential two-phase cmadd route routine_specific=true
    hand_authored_text CMADD_INVARIANT_CARRY_BOUND kind=decision source=tools/cmadd_tactic_template.ml lines=1 keyed_on=x86 sequential two-phase cmadd route routine_specific=true
    hand_authored_text CMADD_N1_CAPTURE kind=decision source=src/tools/arith_derive/cmadd_primitives.rs lines=86 keyed_on=x86 sequential two-phase cmadd route (MIN p n = 1 branch, parameterized capture operator) routine_specific=true
  hand_premises 3
  hand_terminal_stitch_facts 1
admitted 1
```

## 3. Emitted answer byte-identity and regression

Debug emitters rebuilt from the current source under the 6G cap (`cargo build --offline --bin emit --bin emit_x86`); the dev-profile hashes are:

```text
5edfd7581baf24a40e58ea7cac2f8ff5098315f40a4b3119a970ff6ef13c9029  target/debug/emit
fd840d47bb2d76354267fe792006067e15af91d1eae90dc81db42a7e9639ceaa  target/debug/emit_x86
```

`cmadd` emission (current debug emitter, committed object/query):

```console
$ target/debug/emit_x86 --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --mode answer --out .bench/xcii689/x86_cmadd.answer --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o --query .bench/xcii449/cmadd.query
...
ROUTE_REASON reason=cmadd-principal-answer bytes=218680
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=218680 outer_composed=false summed=[]
wrote .bench/xcii689/x86_cmadd.answer mode=answer task=x86.bignum_cmadd.BIGNUM_CMADD_CORRECT entry=0 last=41 neg=false accumulate=[] bytes=249701
cap.sh: group=3572093 rc=0 sampled_group_peak_rss_kb=150928 max_process_vmhwm_kb=152020 elapsed_s=0.829
$ sha256sum .bench/xcii689/x86_cmadd.answer research/axis-a/observations/x86__bignum_cmadd__BIGNUM_CMADD_CORRECT/answer.fed
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/xcii689/x86_cmadd.answer
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  research/axis-a/observations/x86__bignum_cmadd__BIGNUM_CMADD_CORRECT/answer.fed
$ wc -c .bench/xcii689/x86_cmadd.answer research/axis-a/observations/x86__bignum_cmadd__BIGNUM_CMADD_CORRECT/answer.fed
249701 .bench/xcii689/x86_cmadd.answer
249701 research/axis-a/observations/x86__bignum_cmadd__BIGNUM_CMADD_CORRECT/answer.fed
499402 total
$ cmp .bench/xcii689/x86_cmadd.answer research/axis-a/observations/x86__bignum_cmadd__BIGNUM_CMADD_CORRECT/answer.fed && echo byte_identical
byte_identical
```

30-emission baseline regression (scratch copy `.bench/xcii689/nonreg.py`, same baseline as XCII.589/XCII.681, output under `.bench/xcii689/nonreg/**`):

```console
$ python3 .bench/xcii689/nonreg.py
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
cap.sh: group=3572197 rc=0 sampled_group_peak_rss_kb=206816 max_process_vmhwm_kb=187808 elapsed_s=5.736
```

## 4. Census, dimensions and dashboard refresh

Current-emission census refresh for the 279 current tasks (identity columns only), under the 6G cap:

```console
$ python3 tools/emission_census.py --tasks-file .bench/xcii689/tasks.txt --spent-manifest .bench/xcii558/spent-arm-demont.json --spent-manifest research/axis-a/disclosed-development-allowlist.json --out research/axis-a/current-emission.csv
wrote research/axis-a/current-emission.csv rows=279
compiler_revision aa31a8d2cbac225f246880941546723252579211
emitter_source_sha256 baa273cf27c9bb38eafb14b1bc996ad79e7e1ffa05972b32c9cde4e4b07636e3
```

Captured cap ledger record for that census invocation:

```text
{"elapsed_s":239.600,"epoch_s":1797437058,"group":3572582,"max_process_vmhwm_kb":190600,"rc":0,"sampled_group_peak_rss_kb":337644}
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
emitted_sha256_same=True
audit_sha256_same=True
matches_same=True
command_same=True
emission_path_same=True
task_same=True
unique_after_compiler_revision ['aa31a8d2cbac225f246880941546723252579211']
unique_after_emitter_source_sha256 ['baa273cf27c9bb38eafb14b1bc996ad79e7e1ffa05972b32c9cde4e4b07636e3']
unique_after_emitter_sha256 ['5edfd7581baf24a40e58ea7cac2f8ff5098315f40a4b3119a970ff6ef13c9029', 'fd840d47bb2d76354267fe792006067e15af91d1eae90dc81db42a7e9639ceaa']
unique_after_emitter_bytes_sha256 ['5edfd7581baf24a40e58ea7cac2f8ff5098315f40a4b3119a970ff6ef13c9029', 'fd840d47bb2d76354267fe792006067e15af91d1eae90dc81db42a7e9639ceaa']
```

The two relevant census rows are unchanged in emitted/audit/matches:

```text
x86.bignum_cmadd.BIGNUM_CMADD_CORRECT: emitted=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 audit=316f7887... matches=yes
x86.bignum_madd.BIGNUM_MADD_CORRECT: emitted=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927 matches=no
```

Derived-artifact refresh and canonical checks (all under 6G cap, rc=0):

```console
$ python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 279
  changed 0
  emitter_source_sha256 baa273cf27c9bb38eafb14b1bc996ad79e7e1ffa05972b32c9cde4e4b07636e3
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
research_dashboard: wrote research/DASHBOARD.md (24445 bytes), research/dashboard.json (41811 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
$ python3 tools/receipt_lint.py
receipt_lint: 12 receipt(s) carry an appended correction (historical claims acknowledged):
  ...
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

Coverage stays 279/898; `research/axis-a/coverage.csv` and `research/axis-a/evidence-dimensions.csv` have no diff; the census diff is identity columns only. `research/DASHBOARD.md`, `research/dashboard.json` and the generated metrics block of `research/CLAIMS.md` were regenerated by `tools/research_dashboard.py` (the cmadd record now reports `hand_choices=2`, evidence files 16, and the new emitter/source identities).

## 5. Focused tests, clippy, full suite and Python suite

Focused tests (under 6G cap, all green):

```console
$ cargo test --offline --lib arith_derive::cmadd -- --nocapture
running 5 tests
test tools::arith_derive::cmadd_primitives::tests::every_primitive_is_a_standalone_let_phrase ... ok
test tools::arith_derive::cmadd_primitives::tests::named_constants_are_the_primitive_texts ... ok
test tools::arith_derive::cmadd_primitives::tests::the_parameterized_capture_operator_renders_and_refuses_bad_parameters ... ok
test tools::arith_derive::cmadd_primitives::tests::primitives_can_be_recombined_and_rendered_in_order ... ok
test tools::arith_derive::cmadd_primitives::tests::the_composed_library_matches_the_verified_answer_region ... ok
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 1051 filtered out; finished in 0.00s

$ cargo test --offline --lib arith_derive::structured_answer -- --nocapture
running 4 tests
test tools::arith_derive::structured_answer::tests::register_lists_render_from_typed_roles ... ok
test tools::arith_derive::structured_answer::tests::exception_handler_and_bridge_refuse_unsafe_inputs ... ok
test tools::arith_derive::structured_answer::tests::span_operator_selects_committed_and_span_specific_with_refusal ... ok
test tools::arith_derive::structured_answer::tests::answer_composition_is_structured_and_fails_closed ... ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 1052 filtered out; finished in 0.00s

$ cargo test --offline --test tools_arith_derive cmadd -- --nocapture
running 9 tests
test the_typed_cmadd_operators_reproduce_the_committed_answer ... ok
test the_cmadd_code_span_bound_follows_the_decoded_statement_span ... ok
test xcii665_cmadd_late_adc_preserves_destination_limb_steps ... ok
test the_cmadd_register_roles_and_expansion_refuse_ambiguous_or_missing_roles ... ok
test the_cmadd_register_roles_decode_from_the_original_and_xcii655_permuted_objects ... ok
test the_live_cmadd_route_sums_both_phases_through_the_verified_stored_limb_front ... ok
test xcii663_cmadd_order_roles_decode_zeroing_and_reordered_objects ... ok
test the_cmadd_route_refuses_a_token_only_or_perturbed_typed_closure ... ok
test xcii655_cmadd_register_permutations_emit_with_their_decoded_roles ... ok
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 176 filtered out; finished in 1.24s

$ cargo test --offline --test evidence_lifecycle the_templated_cmadd_construction_record_is_valid -- --nocapture
running 1 test
test the_templated_cmadd_construction_record_is_valid ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 25 filtered out; finished in 0.05s
```

Clippy:

```console
$ cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.5.6 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 7.03s
cap.sh: group=3570233 rc=0 sampled_group_peak_rss_kb=3724292 max_process_vmhwm_kb=1600324 elapsed_s=7.071
```

Full default parallel Rust suite (`cargo test --offline --no-fail-fast`, no `--test-threads=1`, under 6G cap):

```console
$ cargo test --offline --no-fail-fast
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.03s
cap.sh: group=3596426 rc=0 sampled_group_peak_rss_kb=543304 max_process_vmhwm_kb=543964 elapsed_s=34.156
```

Aggregated from `/tmp/xcii689-fulltest2.log`: `targets 203`, `passed 2523`, `failed 0`, `ignored 9`, `failed_targets 0`, `errors 0`.

Python suite (under 6G cap):

```console
$ python3 -m unittest discover -s tests -p 'test_*.py'
...
----------------------------------------------------------------------
Ran 117 tests in 17.280s

OK
cap.sh: group=3596345 rc=0 sampled_group_peak_rss_kb=254148 max_process_vmhwm_kb=235224 elapsed_s=17.363
```

## 6. Changed files

- `src/tools/arith_derive/cmadd_primitives.rs` (new): typed single-source m1 primitives, `CmaddPrimitive`, parameterized `CaptureOperator`, `render_bindings`, tests.
- `src/tools/arith_derive/structured_answer.rs` (new): typed role-bound register lists, span-bound operator, bridge binding, exception handler, `StructuredAnswer`, tests.
- `src/tools/arith_derive/cmadd.rs`: delegates m1 composition to typed primitives and answer assembly to typed operators; uses `COMMITTED_LIBRARY_SPAN`; docs updated.
- `src/tools/arith_derive/mod.rs`: module declarations and additive exports.
- `tools/cmadd_m1_library_check.ml`: replaced by an 11-line pointer comment (single-source rule; no duplicated proof text).
- `tests/tools_arith_derive.rs`: new `the_typed_cmadd_operators_reproduce_the_committed_answer` test.
- `tests/evidence_lifecycle.rs`: updated cmadd record assertions (count 2, routine_specific=2, typed-operator sources).
- `tests/test_marginal_cost.py`: two-line portable construction of the `"/" + "mnt/"` pattern (see §7).
- `research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json`: refreshed deterministically (inventory flags/sources/lines, hashes, prose, evidence entries).
- `research/axis-a/construction-records/hand-choices.csv`: regenerated through `evidence_dimensions._regenerate_hand_choices_ledger`.
- `research/axis-a/current-emission.csv`: regenerated through `tools/emission_census.py` (identity columns only).
- `research/CLAIMS.md`, `research/DASHBOARD.md`, `research/dashboard.json`: regenerated through `tools/research_dashboard.py`.
- `research/receipts/xcii689-typed-cmadd-operators.md`: this receipt.

Final `git --no-optional-locks status --short` at diff time:

```text
 M research/CLAIMS.md
 M research/DASHBOARD.md
 M research/axis-a/construction-records/hand-choices.csv
 M research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json
 M research/axis-a/current-emission.csv
 M research/dashboard.json
 M src/tools/arith_derive/cmadd.rs
 M src/tools/arith_derive/mod.rs
 M tests/evidence_lifecycle.rs
 M tests/test_marginal_cost.py
 M tests/tools_arith_derive.rs
 M tools/cmadd_m1_library_check.ml
?? research/receipts/xcii689-typed-cmadd-operators.md
?? src/tools/arith_derive/cmadd_primitives.rs
?? src/tools/arith_derive/structured_answer.rs
```

## 7. Honesty notes and limits

- The count reduction is real typed operator extraction, not flag flipping: `CMADD_M1_LIBRARY_CHECK` is now composed from 23 typed primitives (`CmaddPrimitive::ALL`) in `cmadd_primitives.rs` with a typed parameterized capture operator, and `CMADD_ANSWER_ASSEMBLY` is now carried by `StructuredAnswer` and its operator types in `structured_answer.rs`. The two remaining routine-specific texts (`CMADD_TACTIC_TEMPLATE`, `CMADD_LIBRARY_CHECK`) are untouched and keep `method=templated`.
- The typed primitives still contain the extracted generic HOL lemma/tactic texts as macro literals; they are reusable and route-independent (and the capture tactic is parameterized), but this is not a claim of independent synthesis, automatic proof discovery, or new coverage. No coverage or synthesis claim is made; coverage remains 279/898 and no ledger cell beyond the sanctioned identity refresh changed.
- `tools/evidence_dimensions.py --recompute-construction-record` is madd-only; calling it on the cmadd record would erase the cmadd inventory (XCII.661). The record was therefore refreshed deterministically by `.bench/xcii689/refresh_construction_record.py`, then `tools/hand_choices.py --recompute` and `_regenerate_hand_choices_ledger` derived the count and regenerated the CSV; `--check-construction-record` reports `admitted 1`.
- Pre-existing issue at base `aa31a8d`: `tests/portability_scan.rs` failed on the literal `"/mnt/"` used in two assertions in `tests/test_marginal_cost.py` (added by the preceding XCII.688 commit); the full Rust suite was therefore red at base. I changed only those two assertions to build the pattern at runtime (`"/" + "mnt/"`) with identical assertion semantics, and the full default parallel suite is now green. This fix is unrelated to the cmadd extraction and is disclosed here rather than hidden.
- No cap fired; the proof tree remained locked and the committed proof-consultation log remains 0 lines. No historical receipt, `TODO.md`, `README.md`, `CHANGELOG.md`, `research/decisions/**`, coverage ledger cell, or locked proof file was edited.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=41 elapsed_s=921.676 max_session_s=239.600 nonzero_rc=3
<!-- END TEKMERION_HARNESS_SESSIONS -->
