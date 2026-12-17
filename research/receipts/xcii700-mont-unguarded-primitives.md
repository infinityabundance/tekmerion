# XCII.700 — unguarded Montgomery tactical operations extracted into typed reusable primitives (T11.112.2)

- **Date:** 2026-12-17
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`
- **Base commit:** `bbb32ff9af4deef9ebf2d44105fe04e9357280b5` (short `bbb32ff8`; no commit, push, tag, merge, branch switch or publish was performed)
- **Deliverable:** T11.112.2 — extract the reusable mathematical operations embedded in the unguarded x86 Montgomery-reduction closes (`MontReductionPlan::unguarded`, the former `MONT_UNGUARDED_MASK_TACTIC` and `MONT_UNGUARDED_CONDITIONAL_TACTIC` in `src/tools/emit.rs`) into typed, first-class, proof-producing primitives, with tests, no task/modulus/register literal keys, and byte-identical emissions.
- **Result in one line:** new `src/tools/arith_derive/mont_unguarded_primitives.rs` defines 74 typed, named, single-source primitives (66 reusable + 8 tactic-glue) across 8 classes, with typed `MontUnguardedPrimitive` / `MontUnguardedRecipe` / `MontUnguardedBindings` composition; `emit.rs` now assembles both closes through the typed recipes (`-701/+82` lines there); the composed templates, the three deamont answers (`45fb3622…` 7,323 B, `2a78216c…` 25,817 B, `acab67c3…` 25,821 B) and the 30/30 baseline are byte-identical; the 279-row emission census is identity-only (233 yes / 46 no unchanged); full Rust suite `passed=2560 failed=0 ignored=9`, clippy `-D warnings` rc=0, Python `122/122 OK`; no cap fired, proof tree remained locked, exposure log remained 0 lines.

No `TODO.md`, `research/decisions/**`, historical receipts, historical experiment directories, `research/axis-a/coverage.csv`, canonical coverage/evidence ledger cells, `README.md`, `CHANGELOG.md`, proof tree or exposure log were edited. Scratch lives under git-ignored `.bench/xcii700/**`. No coverage, synthesis or kernel proof claim is made.

## 1. Resource record and limits

`free -g` and `sh tools/mem_guard.sh --cap 6G` before the heavy runs:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          38          70           1          15          87
Swap:            125           8         117
mem_guard: available_gb=87 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=29 chosen_gb=6 verdict=allow reason=ok
```

Every cargo command ran through `tools/cap_cargo.sh --timeout <secs> 6G -- cargo ...` with `TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii700/sessions.jsonl`; Python heavy commands ran through `tools/cap.sh --timeout <secs> 6G -- ...` with the same ledger. No memory cap fired (`rc=101` in the first focused run was test assertion failures in the new tests' own expectations, corrected and re-run green; it was not a cap). All cargo/test/session runs were sequential, one heavy command at a time. The ledger contains 18 sessions: `nonzero_rc=1` (the corrected first focused test run), every other session `rc=0`.

Limits: the proof tree was never opened or chmod-ed (all roots remained mode `0000`); no HOL Light proof or kernel capture was run; no human proof was read; exposure log `research/axis-a/proof-consultations.jsonl` stayed 0 lines (`python3 tools/proof_access.py status` reports `locked=true`, `content_read=false`, `state_manifest_used_for_locked=false`).

## 2. What was extracted, and what remains tactic-specific

New module `src/tools/arith_derive/mont_unguarded_primitives.rs` (2,535 lines; wired by `mod mont_unguarded_primitives;` and additive `pub use mont_unguarded_primitives::*;` in `src/tools/arith_derive/mod.rs`). Each primitive is authored once as a macro literal (single source of truth), with a `pub const` string and a typed [`MontUnguardedPrimitive`] view exposing `text()`, `name()`, `binding()`, `class()`, `scope()`, `obligations()` and `is_routine_specific()` (always `false`; no routine/task/modulus/register literal keys).

Typed vocabulary and operators:

- `MontUnguardedClass`: `MaskAlgebra`, `TermInspection`, `ExpressionNormalisation`, `ConditionalSelection`, `WeightedCarryChain`, `CorrectionBound`, `CongruenceClosure`, `TacticGlue`.
- `MontUnguardedScope`: `Reusable` (66 primitives) / `TacticGlue` (8 primitives).
- `MontUnguardedPrimitive`: 74 named variants; each has obligations/metadata and exact source text. Primitive texts contain no routine id, benchmark path, modulus literal or concrete register name (module test enforces this over split tokens).
- `MontUnguardedRecipe`: `mask_carry()` composes 59 ordered steps; `conditional_select()` composes 26 ordered steps; `render_template()` concatenates the ordered primitive texts; `render(&MontUnguardedBindings)` substitutes decoded bindings through typed arguments.
- `MontUnguardedBindings::from_decoded(modulus, factor_bits, operand)` derives `mask_goal` and `mask_quotient` from the decoded plan values; no task or literal keying.

Extracted reusable mathematics (66 `Reusable` primitives):

- **Mask algebra (1):** `MaskWordIdentity` — the `mask_val` HOL lemma `val(x & -b) = val(x) * b` for `b in {0,1}` in both operand orders (`WORD_AND_MASK`, `COND_CLAUSES`, `VAL_WORD_0`, `BITVAL_CLAUSES`).
- **Term inspection (11):** `NamePredicates`, `ValAtoms`, `Uniq`, `FlatMap`, `BitvalApps`, `CondAtoms`, `RealEqThParenthesised`, `RealEqThBare`, `ContainsTm`, `ContainsValWord`, `LtermValWord`.
- **Expression normalisation (16):** `RealTermConstants`, `ValwordConversion`, `GroundConversion`, `BaseConversion`, `NormConversion`, `ReduceGround`, `GroundBinops`, `NormEq`, `SplitAdd`, `MkRsum`, `BitvalVarOfReal`, `ValWordExact`, `ParseBitvalTerm`, `ReplVal`, `BitvalReal`, `LowRule`.
- **Conditional selection / bounds (6 reusable + 3 bound):** `CaseEqsFor`, `SelectFor`, `ConditionalBoundsFor`, `ConditionalLtSetup`, `ConditionalLtFinish`, `ConditionalLtCaseSplit`, plus `VubGen` (general word bound), `Bub` (`&bitval b <= &1`), `MkVub` (instantiate at concrete width).
- **Weighted carry chain (12):** `ParseOutRaw` (output carry equation parser), `ParseAddRaw` (add carry equation parser), `FindNormRealEqs`, `ChainState`, `MaskLtGoalLimbs`, `MaskOutWordParser`, `MaskOutLimbFacts`, `MaskAddWordParser`, `MaskCarryAddChain`, `MaskCarryUExpression` (E1 pre-correction), `MaskCarryE2Expression` (E2 post-correction), `LtermWeight`.
- **Correction-bound derivation (10):** `MaskCorrectionRelations` (`C + P = 2^F`, `C < P`, `0 <= C`, `T,U,W` bounds), `MaskCorrectionArithLemma`, `MaskCorrectionArithApp`, `MaskCorrectionBitLemma`, `MaskCorrectionBitApp`, `MaskCorrectionTaddLemma`, `MaskCorrectionTaddApp`, plus the conditional `VubGen`/`Bub`/`MkVub`.
- **Quotient/divisibility/congruence closure (10 reusable + 4 conditional entries):** `MaskCongChainLookup`, `CongruenceDropLemma` (`drop_cong_lemma`), `MaskCongGoalSwap`, `MaskCongAfterRw`, `MaskCongCaseSplit`, `ModUniqueInverseMask`, `ConditionalCongSetup`, `ConditionalCongAfterRw`, `ConditionalCongCaseSplit`, `ModUniqueInverseConditional`.

What remains tactic-specific (8 `TacticGlue` primitives, clearly marked): `TacticParenOpen`, `TacticParenCloseMask`, `TacticParenCloseConditional`, `MaskBodyApply`, `MaskBodyDispatch` (the `TAUT` implication over `@B@`/`@Q@`), `MaskFinalBoundAndCong`, `ConditionalBodyDispatch` (instantiate the unguarded implication with the decoded statement), `ConditionalFinalBoundAndCong` (dispatch to `lt_tac`/`cong_tac`). These are the outer OCaml parentheses, goal/statement instantiation and branch wiring; they are not portable mathematics.

`src/tools/emit.rs` (`-701/+82` lines): both former long string constants were removed. `mont_reduction_close_unguarded` now builds `MontUnguardedBindings::from_decoded(&plan.modulus, plan.factor_bits, &plan.operand)`, selects `MontUnguardedRecipe::conditional_select()` when `plan.x86_cmov > 0` else `MontUnguardedRecipe::mask_carry()`, and calls `render(&bindings)`. The gating expression is unchanged.

## 3. Byte-identity and 30/30 baseline regression evidence

The adapted templates are pinned in the module tests to the previous bytes:

- `MONT_UNGUARDED_MASK_TACTIC`: 22,550 bytes, 515 newlines, sha256 `ad73c73fad0e6061c2461fb407ee33424e25ddc8a08b3d142d18030cd8596dd7`.
- `MONT_UNGUARDED_CONDITIONAL_TACTIC`: 6,472 bytes, 153 newlines, sha256 `b7d1f2b2a811a740beb5c66ff980af17b773e1f2335c527bee6434181fb04e5e`.

The three deamont answers re-emitted with the rebuilt debug emitter (`target/debug/emit`, sha256 `51a2ffba850d68aed5592dfd8f22636c0af937311aa73c8802998901fa771771`; `target/debug/emit_x86`, sha256 `c0d51b729bc61cf7a04f6341d83636fc4c65784a76ff3e7855eedbeaac05a0ed`), compared with the XCII.682 committed answers:

```text
45fb36228b4f1b49a816267edc1c1f1ad0f40b3e5627c5f76051272e23ad77a2  .bench/xcii700/deamont/p256_alt.answer
45fb36228b4f1b49a816267edc1c1f1ad0f40b3e5627c5f76051272e23ad77a2  .bench/xcii682/p256_alt.answer
 7323 .bench/xcii700/deamont/p256_alt.answer
 7323 .bench/xcii682/p256_alt.answer
p256_alt_identical_to_xcii682=yes
2a78216c56acd5267e1ad0d12e1cd0d686f58f3d00960a3ed4ce483e8df79491  .bench/xcii700/deamont/p384.answer
2a78216c56acd5267e1ad0d12e1cd0d686f58f3d00960a3ed4ce483e8df79491  .bench/xcii682/p384.answer
25817 .bench/xcii700/deamont/p384.answer
25817 .bench/xcii682/p384.answer
p384_identical_to_xcii682=yes
acab67c3b97f72087d6547423c9bf0c0b6e7e48168d685ad4eaf096fd354dcd0  .bench/xcii700/deamont/p384_alt.answer
acab67c3b97f72087d6547423c9bf0c0b6e7e48168d685ad4eaf096fd354dcd0  .bench/xcii682/p384_alt.answer
25821 .bench/xcii700/deamont/p384_alt.answer
25821 .bench/xcii682/p384_alt.answer
p384_alt_identical_to_xcii682=yes
```

30-emission baseline regression (`.bench/xcii700/nonreg.py`, same baseline as XCII.589/XCII.681/XCII.689/XCII.690):

```text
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
```

## 4. Census and derived-artifact refresh

Current-emission census for the 279 current tasks (identity columns only), under the 6G cap:

```console
$ tools/cap.sh --timeout 1800 6G -- python3 tools/emission_census.py --tasks-file .bench/xcii700/tasks.txt --spent-manifest .bench/xcii558/spent-arm-demont.json --spent-manifest research/axis-a/disclosed-development-allowlist.json --out research/axis-a/current-emission.csv
wrote research/axis-a/current-emission.csv rows=279
compiler_revision bbb32ff9af4deef9ebf2d44105fe04e9357280b5
emitter_source_sha256 f3c47d7f640748dea3debde41a1d476cb1857ec56dc91d18c5793c90c7c9dbc3
```

Before/after census comparison (`.bench/xcii700/compare_census.py`): only the four identity columns moved; 279 rows, 233 yes / 46 no unchanged.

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
unique_after_compiler_revision ['bbb32ff9af4deef9ebf2d44105fe04e9357280b5']
unique_after_emitter_source_sha256 ['f3c47d7f640748dea3debde41a1d476cb1857ec56dc91d18c5793c90c7c9dbc3']
unique_after_emitter_sha256 ['51a2ffba850d68aed5592dfd8f22636c0af937311aa73c8802998901fa771771', 'c0d51b729bc61cf7a04f6341d83636fc4c65784a76ff3e7855eedbeaac05a0ed']
x86.bignum_cmadd.BIGNUM_CMADD_CORRECT emitted=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 audit=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 matches=yes
x86.bignum_madd.BIGNUM_MADD_CORRECT emitted=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927 audit=1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278 matches=no
```

Construction-record source-hash refresh: because `src/tools/emit.rs` changed, the `src/tools/emit.rs` evidence `sha256` field was refreshed in the five construction records that list it (`x86.bignum_deamont_p256_alt`, `x86.bignum_deamont_p384`, `x86.bignum_deamont_p384_alt`, `x86.bignum_demont_p384`, `x86.bignum_demont_p384_alt`) from `49ab2aa5…` to `d2fe0861…`; no count/inventory/decision/prose cell changed; `hand-choices.csv` was regenerated deterministically via `evidence_dimensions._regenerate_hand_choices_ledger` (only the five `record_sha256` digests changed).

Derived-artifact refresh and canonical checks (under the 6G cap, rc=0):

```console
$ python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 279
  changed 0
  emitter_source_sha256 f3c47d7f640748dea3debde41a1d476cb1857ec56dc91d18c5793c90c7c9dbc3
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
research_dashboard: wrote research/DASHBOARD.md (25997 bytes), research/dashboard.json (43909 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

Coverage stays **279/898**; `research/axis-a/coverage.csv` is unchanged (sha256 `200b4406db2d49e3f2032bef86bada4a839452e113bdc538395b1e7bfcda8dd4`); `research/axis-a/evidence-dimensions.csv` has `changed 0`; the dashboard/CLAIMS diff is only the two identity rows (`emitter_sha256` and `compiler_revision`/`emitter_source_sha256`).

## 5. Tests, clippy and Python suite

Focused new-module tests (11 passed; exact template hashes/lengths, per-primitive digest table, per-class exact-text checks, step segmentation, key-free metadata/text check, binding substitution):

```console
$ tools/cap_cargo.sh --timeout 900 6G -- cargo test --offline --lib mont_unguarded_primitives -- --nocapture
running 11 tests
...
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 1074 filtered out; finished in 0.00s
```

Emit/construction focused tests (including the new `unguarded_x86_close_uses_the_typed_recipes_and_keeps_the_gating` test; the earlier structural refusal tests `arm_demont_is_a_typed_refusal_without_a_placeholder` and `mont_reduction_tactic_is_structural_and_meson_free` still pass):

```console
$ tools/cap_cargo.sh --timeout 900 6G -- cargo test --offline --lib constructive_shape_tests -- --nocapture
running 25 tests
...
test tools::emit::constructive_shape_tests::unguarded_x86_close_uses_the_typed_recipes_and_keeps_the_gating ... ok
...
test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 1060 filtered out; finished in 0.00s
```

`tools_arith_derive` integration tests:

```console
$ tools/cap_cargo.sh --timeout 1200 6G -- cargo test --offline --test tools_arith_derive
running 186 tests
...
test result: ok. 186 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.12s
```

Clippy (`-D warnings`, under 6G cap):

```console
$ tools/cap_cargo.sh --timeout 1200 6G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.5.6 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 20.43s
cap.sh: group=250796 rc=0 sampled_group_peak_rss_kb=1728444 max_process_vmhwm_kb=1655164 elapsed_s=20.486
```

Full Rust suite (single build job/test thread under the 6G cap, rc=0):

```console
$ tools/cap_cargo.sh --timeout 1800 6G -- cargo test --offline --no-fail-fast
...
205 occurrences of "test result: ok"; 0 "test result: FAILED"
targets=205 passed=2560 failed=0 ignored=9
cap.sh: group=252575 rc=0 sampled_group_peak_rss_kb=417872 max_process_vmhwm_kb=374376 elapsed_s=72.795
```

Python suite (under the 6G cap, rc=0):

```console
$ tools/cap.sh --timeout 900 6G -- python3 -m unittest discover -s tests -p 'test_*.py'
Ran 122 tests in 20.249s

OK
cap.sh: group=274209 rc=0 sampled_group_peak_rss_kb=201384 max_process_vmhwm_kb=234236 elapsed_s=20.321
```

## 6. Changed and new files

New:
- `src/tools/arith_derive/mont_unguarded_primitives.rs` (typed primitives, recipes, bindings, module tests)
- `research/receipts/xcii700-mont-unguarded-primitives.md` (this receipt)

Modified:
- `src/tools/arith_derive/mod.rs` (`mod mont_unguarded_primitives;`, additive `pub use`)
- `src/tools/emit.rs` (unguarded close uses typed recipes; new gating test; `-701/+82` lines)
- `research/axis-a/current-emission.csv` (regenerated identity columns through `tools/emission_census.py`)
- `research/axis-a/construction-records/x86.bignum_{deamont_p256_alt,deamont_p384,deamont_p384_alt,demont_p384,demont_p384_alt}.BIGNUM_*.construction.json` and `hand-choices.csv` (source `sha256` evidence refreshed; ledger regenerated)
- `research/CLAIMS.md`, `research/DASHBOARD.md`, `research/dashboard.json` (regenerated through `tools/research_dashboard.py`)

Not modified: `TODO.md`, `research/decisions/**`, historical receipts, historical experiment directories, `research/axis-a/coverage.csv`, canonical coverage/evidence ledger cells, `README.md`, `CHANGELOG.md`, `Cargo.toml`, proof trees, exposure log.

## 7. Repository state

```text
$ tools/receipt_state.sh
base=bbb32ff9af4deef9ebf2d44105fe04e9357280b5 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

No commit, push, tag, merge, branch switch or publish was performed.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=18 elapsed_s=589.199 max_session_s=245.935 nonzero_rc=1
<!-- END TEKMERION_HARNESS_SESSIONS -->
