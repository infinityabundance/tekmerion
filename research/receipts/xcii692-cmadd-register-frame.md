# XCII.692 — cmadd register-role/frame independence (T11.109.2 follow-up)

- **Date:** 2026-12-16
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Base:** `150ee719041690fc3d26bd0f7e4a6535bde691cd` (`staging`)
- **State at write time (`tools/receipt_state.sh`):**

```text
base=150ee719041690fc3d26bd0f7e4a6535bde691cd branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

- **Deliverable:** make the cmadd construction genuinely register-role/frame
  independent at the decoded-role level, fix the statement adaptation in a new
  fresh-seed generator, refreeze the engine at current HEAD `150ee71`, and run
  a fresh-seed sequential sealed kernel sweep.
- **Result in one line:** the root cause of the XCII.691 register `tryfind`
  failures was found to be twofold — (a) the widened 2-byte `push r12–r15`
  shifted the post-push entry so the frozen query's `pc + 0x1` landed inside
  the push instruction and `X86_CONV` found no decode theorem at offset 1
  (`option_get None` inside `tryfind`), and (b) the answer library's
  `CMADD_REGS` kept-read frame and the query's `MAYCHANGE` list omitted the
  widened role registers. The production emitter now derives a typed
  `CmaddKeptReadFrame` from decoded roles and decoded instruction
  effects/operands (original roles stay byte-identical `316f7887…`/249,701 B);
  the new generator adapts the entry offset, span/exit and conservatively widens
  `MAYCHANGE`; the final frozen engine and artifacts verify; the 279-row census
  identity refresh keeps `matches` yes 233/no 46 and the cmadd answer unchanged;
  the fresh seed `6921` population produced 8 distinct sound register objects
  deduped against all prior manifests including XCII.691, all **8/8 emitted**
  and **8/8 kernel-checked** under the final frozen engine (`hyp=0`, `frees=0`,
  `axiom_mask=1,2,3`, own-object bound, **0 caps**), with 8 distinct answer
  hashes; admission class is `ConclusionMismatch` on all 8 because the adapted
  variant statement intentionally changes the original task's conclusion
  digest.

No commit, push, tag, merge, branch switch, or publish was performed. `TODO.md`,
`research/decisions/**`, historical receipts, historical experiment directories,
`research/axis-a/coverage.csv`, canonical coverage cells, and the locked proof
tree were not edited. Scratch is under the git-ignored `.bench/xcii692/**`.

## 0. Resources, caps and limits

`sh tools/mem_guard.sh --cap 8G` immediately before the final sweep:

```text
mem_guard: available_gb=30 full_avg10=0.00 class=custom class_cap_gb=8 recommended_gb=10 chosen_gb=8 verdict=allow reason=ok
```

Recorded in `.bench/xcii692/resource_before.txt` and
`.bench/xcii692/resource_before_afresweep.txt`. Every heavy command ran one at a
time with
`TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii692/sessions.jsonl`
(ledger final 133 records as shown in the footer; no memory cap fired;
`capped=0` on every variant). Build/census/tools used 6G; each kernel proof used
**8G** (never raised) with a 900 s timeout per variant. The proof tree stayed
locked (`"locked": true`, mode `0000`) and
`research/axis-a/proof-consultations.jsonl` stayed 0 lines. No HOL proof build
was run in the foreground; the sequential sweep ran one HOL process at a time.

## 1. Root-cause fix: typed kept-read frame and frame-independent emitter

The XCII.691 register logs showed `Failure("tryfind")` at the first simulated
`Stepping to state s1`. In the prelude, `X86_CONV` selects the decode theorem
for the current `read RIP` offset via `tryfind`; for a 2-byte
`push r12`–`push r15`, the fixed statement entry `pc + 1` points into the middle
of the push, so `decode_ths.(1)` is `None`, `option_get` raises, `tryfind`
exhausts its list and rethrows bare `Failure("tryfind")`. The frame/MAYCHANGE
limitations are real too and are fixed alongside the entry offset:

- **New typed operator:** `src/tools/arith_derive/cmadd_frame.rs` defines
  `CmaddFrameRegister` (typed x86-64 general register with canonical HOL name
  and decoded operand/alias parsing) and `CmaddKeptReadFrame::from_decoded`
  (derives membership from the decoded `CmaddRegisterRoles` and from every
  decoded instruction operand and `instruction_effects` result). It fails
  closed on unsupported/reserved/ambiguous registers and malformed memory
  operands, and renders the exact committed
  `let CMADD_REGS = [...] ;;` phrase in canonical order plus `CF`/`ZF`.
- **Production assembly:** `cmadd_library_with_frame_from_repo` replaces the
  single committed `CMADD_REGS` phrase from the typed frame;
  `cmadd_assembled_answer_with_frame_from_repo` validates the roles and frame
  and assembles the rest unchanged. The compatibility 4-argument
  `cmadd_assembled_answer_from_repo` derives the frame from exact canonical
  register tokens in the expanded tactic and keeps the old library path for
  tactic-shaped validation errors. `src/tools/emit.rs` now decodes the object's
  roles and typed frame in `cmadd_decoded_roles_and_frame` at answer assembly
  and passes them to the new operator. No routine/task/register literal key is
  used; original roles `{i=R10,h=R11,r=RBX}` remain byte-identical.
- **Generator statement adaptation:** `research/experiments/xcii692/generate_cmadd_variants.py`
  (derived from XCII.691, which is untouched) decodes the entry offset as the
  trimmed address of the first instruction after the leading push prologue
  (`1` for `push rbx`, `2` for `push r12–r15`), generates the variant query by
  replacing only span, entry, exit and the single `MAYCHANGE` register-clobber
  list, widens the clobber list conservatively to the original allowed set plus
  the mutated role registers (never removing an original), checks reverse
  substitution equals the frozen statement, and checks layout/MAYCHANGE
  round-trip and determinism.

Typed tests were added in `cmadd_frame.rs` (`original_roles_render_the_committed_kept_read_frame_byte_for_byte`,
`widened_roles_are_derived_from_decoded_roles_and_effects`,
`frame_operator_refuses_unsupported_or_ambiguous_registers`,
`tactic_token_frame_ignores_labels_and_extracts_exact_registers`) and in
`tests/tools_arith_derive.rs`
(`the_cmadd_kept_read_frame_is_derived_and_widens_for_r12_r15`, proving the
original frame/answer byte identity `316f7887…`/249,701 B, a widened `R13`
frame, missing-role refusal and `R16` refusal). Python tests in
`research/experiments/xcii692/test_generator.py` cover fresh seed 6921, the
widened decoded pool, all prior manifests including XCII.691, rewrite
soundness/refusals, exact 2-byte-push layout, statement entry/MAYCHANGE
adaptation, determinism and the frozen-engine baseline contract.

## 2. Frozen engine and artifacts at current HEAD `150ee71`

Release build (6G cap):

```console
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii692/sessions.jsonl \
    CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
    tools/cap.sh --timeout 3600 6G -- cargo build --release --offline
   Compiling tekmerion v0.5.6 (/mnt/1tb_kingston/Tekmerion)
    Finished `release` profile [optimized + debuginfo] target(s) in 1m 11s
cap.sh: group=3879542 rc=0 sampled_group_peak_rss_kb=3001444 max_process_vmhwm_kb=2264080 elapsed_s=71.522
```

```console
$ sha256sum target/release/emit target/release/emit_x86 Cargo.lock
65b56bafbbcac3acdd3e5c2cc4d3b185d85db22e15ea082ffe17684bf5789fc0  target/release/emit
74c8c699cbb15f24f59e1f4fd2edab1b3fca53bcfc86cdca456fc66b826a023e  target/release/emit_x86
1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1  Cargo.lock
$ stat -c '%s %n' target/release/emit target/release/emit_x86 Cargo.lock
6114096 target/release/emit
6250568 target/release/emit_x86
2392 Cargo.lock
```

Deterministic refreeze twice and update (`research/sealed/frozen.json`):

```console
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/freeze_sealed_engine.py --out .bench/xcii692/frozen_run1.json
freeze_sealed_engine: wrote .bench/xcii692/frozen_run1.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=3883052 rc=0 sampled_group_peak_rss_kb=29388 max_process_vmhwm_kb=28872 elapsed_s=0.064
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/freeze_sealed_engine.py --out .bench/xcii692/frozen_run2.json
freeze_sealed_engine: wrote .bench/xcii692/frozen_run2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=3883101 rc=0 sampled_group_peak_rss_kb=24032 max_process_vmhwm_kb=29472 elapsed_s=0.063
$ cmp .bench/xcii692/frozen_run1.json .bench/xcii692/frozen_run2.json && echo byte_identical=yes
byte_identical=yes
$ sha256sum .bench/xcii692/frozen_run1.json .bench/xcii692/frozen_run2.json research/sealed/frozen.json
420c538d321763b9046a969223902787b0227e26d3cdb1128d7cfef18f755c08  .bench/xcii692/frozen_run1.json
420c538d321763b9046a969223902787b0227e26d3cdb1128d7cfef18f755c08  .bench/xcii692/frozen_run2.json
420c538d321763b9046a969223902787b0227e26d3cdb1128d7cfef18f755c08  research/sealed/frozen.json
```

Content-addressed artifact store/verify (new final blobs < 8 MiB, mode 644):

```console
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/frozen_artifact.py store --manifest research/sealed/frozen.json
store: emit digest=65b56bafbbcac3acdd3e5c2cc4d3b185d85db22e15ea082ffe17684bf5789fc0 uncompressed=6114096 stored=1762228 path=research/sealed/artifacts/sha256/65b56bafbbcac3acdd3e5c2cc4d3b185d85db22e15ea082ffe17684bf5789fc0.xz
store: emit_x86 digest=74c8c699cbb15f24f59e1f4fd2edab1b3fca53bcfc86cdca456fc66b826a023e uncompressed=6250568 stored=1786968 path=research/sealed/artifacts/sha256/74c8c699cbb15f24f59e1f4fd2edab1b3fca53bcfc86cdca456fc66b826a023e.xz
store=ok stored=2 total_store_bytes=45185868 budget_bytes=20971520
$ chmod 644 research/sealed/artifacts/sha256/*.xz
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json
verify: emit ok digest=65b56bafbbcac3acdd3e5c2cc4d3b185d85db22e15ea082ffe17684bf5789fc0 bytes=6114096 stored=1762228 path=research/sealed/artifacts/sha256/65b56bafbbcac3acdd3e5c2cc4d3b185d85db22e15ea082ffe17684bf5789fc0.xz
verify: emit_x86 ok digest=74c8c699cbb15f24f59e1f4fd2edab1b3fca53bcfc86cdca456fc66b826a023e bytes=6250568 stored=1786968 path=research/sealed/artifacts/sha256/74c8c699cbb15f24f59e1f4fd2edab1b3fca53bcfc86cdca456fc66b826a023e.xz
verify=ok artifacts=2 store=research/sealed/artifacts
```

Baseline and regression identity under the final frozen engine:

```console
$ target/release/emit_x86 --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
    --query .bench/xcii522/cmadd.statement.txt \
    --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --mode answer --out .bench/xcii692/baseline_original.answer
wrote .bench/xcii692/baseline_original.answer mode=answer task=x86.bignum_cmadd.BIGNUM_CMADD_CORRECT entry=0 last=41 neg=false accumulate=[] bytes=249701
$ sha256sum .bench/xcii692/baseline_original.answer
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/xcii692/baseline_original.answer
$ ... tools/cap.sh --timeout 900 6G -- python3 .bench/xcii690/nonreg.py
total=30 diff=0
cap.sh: group=3882795 rc=0 sampled_group_peak_rss_kb=199936 max_process_vmhwm_kb=180756 elapsed_s=5.843
$ cat .bench/xcii692/regression.log
baseline_original 316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 bytes=249701
xcii691_subst_000 old=abe501bd73a12c2613fc48801715f1551cc8ea5e3038836846c1298f79a80891 new=abe501bd73a12c2613fc48801715f1551cc8ea5e3038836846c1298f79a80891 cmp=identical
xcii691_subst_001 old=abe501bd73a12c2613fc48801715f1551cc8ea5e3038836846c1298f79a80891 new=abe501bd73a12c2613fc48801715f1551cc8ea5e3038836846c1298f79a80891 cmp=identical
xcii691_subst_007 old=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 new=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 cmp=identical
```

Madd baseline is unchanged `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`
(169,177 B) in the 30/30 comparison. XCII.655's old answer files predate the
XCII.661–666 role/order decode fixes, so the selected prior-answer regression
uses the XCII.691 passing substitution variants, which remain byte-identical.

## 3. Census and derived identity refresh

Debug emitters rebuilt from final source, then the 279-row census with the
XCII.685 spent manifests:

```console
$ ... CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
    tools/cap.sh --timeout 1800 6G -- cargo build --offline --bin emit --bin emit_x86
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 7.07s
$ sha256sum target/debug/emit target/debug/emit_x86
2fa9805d2c03a16ea0d67cabc03a5859ab4bdf37cc7d1218a10de9bd316476e0  target/debug/emit
ac1fa29a6a55d6b48bf40e238f6949286ad04ec5e74ddfbed8e085fbe3771854  target/debug/emit_x86
$ ... tools/cap.sh --timeout 3600 6G -- \
    python3 tools/emission_census.py --tasks-file .bench/xcii685/tasks.txt \
      --spent-manifest .bench/xcii558/spent-arm-demont.json \
      --spent-manifest research/axis-a/disclosed-development-allowlist.json \
      --out research/axis-a/current-emission.csv
wrote research/axis-a/current-emission.csv rows=279
compiler_revision 150ee719041690fc3d26bd0f7e4a6535bde691cd
emitter_source_sha256 483e74da048e24555c3de8db114650e271a53d16227d585ac2a0f0abb3512c23
cap.sh: group=3883352 rc=0 sampled_group_peak_rss_kb=335528 max_process_vmhwm_kb=190752 elapsed_s=244.570
```

Before/after comparison (`.bench/xcii692/emission-before.csv` vs refreshed):

```text
before_rows 279 after_rows 279 task_order_identical True
audit_sha256 changed=0
command changed=0
compiler_revision changed=279
emission_path changed=0
emitted_sha256 changed=0
emitter_bytes_sha256 changed=279
emitter_sha256 changed=279
emitter_source_sha256 changed=279
matches changed=0
before_matches Counter({'yes': 233, 'no': 46}) after_matches Counter({'yes': 233, 'no': 46})
cmadd 316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 yes
identity {'compiler_revision': '150ee719041690fc3d26bd0f7e4a6535bde691cd', 'emitter_sha256': 'ac1fa29a6a55d6b48bf40e238f6949286ad04ec5e74ddfbed8e085fbe3771854', 'emitter_source_sha256': '483e74da048e24555c3de8db114650e271a53d16227d585ac2a0f0abb3512c23'}
```

Construction-record source hashes were refreshed identity-only for the changed
source files (`src/tools/arith_derive/cmadd.rs`, `src/tools/emit.rs`; six
records updated, `hand-choices.csv` regenerated; no prose/decision/count
changed). Canonical refreshes/checks (all capped 6G, rc=0):

```console
$ ... python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 279
  changed 0
  emitter_source_sha256 483e74da048e24555c3de8db114650e271a53d16227d585ac2a0f0abb3512c23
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
research_dashboard: wrote research/DASHBOARD.md (22393 bytes), research/dashboard.json (38923 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
$ ... python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
```

## 4. Fresh-seed generator and statement adaptation

New files under `research/experiments/xcii692/`: `generate_cmadd_variants.py`
(derived from XCII.691, left untouched), `run_sweep.py`, `test_generator.py`,
`generator-manifest.json`, `variant-manifest.json`, `sweep-freeze.json`.
Fresh seed `6921` is disjoint from all prior seeds including `6911`/`6912`.
Object-digest dedupe scans 43 prior JSON files (30 with digests, 571 union
digests) including XCII.691; 3 candidates duplicate XCII.691-selected objects
and are skipped; `prior_overlap_selected=0`.

```console
$ ... tools/cap.sh --timeout 1800 6G -- python3 research/experiments/xcii692/generate_cmadd_variants.py
register_permutation: pool=['rbx', 'r10', 'r11', 'r12', 'r13', 'r14', 'r15'] caller=['r10', 'r11'] callee=['rbx', 'r12', 'r13', 'r14', 'r15'] safe_total=30 fresh=24 entry=0x1 frozen_entry=0x1
[register_permutation] variant 000 (cand 001): ret=0x81 span=0x82 entry=0x2 exit=0x7f maychange_add=['R14'] object=c0b890f3346f emitted
[register_permutation] variant 001 (cand 002): ret=0x81 span=0x82 entry=0x2 exit=0x7f maychange_add=['R14'] object=35a924235e1a emitted
[register_permutation] variant 002 (cand 003): ret=0x81 span=0x82 entry=0x2 exit=0x7f maychange_add=['R14'] object=8f7b770dd5bd emitted
[register_permutation] variant 003 (cand 005): ret=0x81 span=0x82 entry=0x2 exit=0x7f maychange_add=['R12'] object=590086ab4921 emitted
[register_permutation] variant 004 (cand 006): ret=0x81 span=0x82 entry=0x2 exit=0x7f maychange_add=['R13'] object=a2c89ae45996 emitted
[register_permutation] variant 005 (cand 008): ret=0x81 span=0x82 entry=0x2 exit=0x7f maychange_add=['R12'] object=504fae2f7fb8 emitted
[register_permutation] variant 006 (cand 009): ret=0x81 span=0x82 entry=0x2 exit=0x7f maychange_add=['R14'] object=1d8400788c17 emitted
[register_permutation] variant 007 (cand 010): ret=0x81 span=0x82 entry=0x2 exit=0x7f maychange_add=['R12'] object=24347092d5d7 emitted
register_permutation       attempts=11 generated=24 consumed=11 selected=8 emitted=8 refused=0 duplicates=3 skipped=3 classes={}
total_variants=8 distinct=8
manifest=research/experiments/xcii692/generator-manifest.json
cap.sh: group=3890344 rc=0 sampled_group_peak_rss_kb=183320 max_process_vmhwm_kb=185444 elapsed_s=2.109
$ ... tools/cap.sh --timeout 600 6G -- python3 research/experiments/xcii692/test_generator.py
Ran 12 tests in 0.219s
OK
cap.sh: group=3890662 rc=0 sampled_group_peak_rss_kb=23860 max_process_vmhwm_kb=27860 elapsed_s=0.266
```

Selected variants have `role_map`/save slot:
`000 {i=r11,h=r14,r=r10}` slot r14; `001 {i=r10,h=r14,r=r11}` slot r14;
`002 {i=r14,h=r10,r=r11}` slot r14; `003 {i=r11,h=r12,r=r10}` slot r12;
`004 {i=r13,h=r11,r=r10}` slot r13; `005 {i=r11,h=r10,r=r12}` slot r12;
`006 {i=r11,h=r10,r=r14}` slot r14; `007 {i=r10,h=r12,r=r11}` slot r12.
All queries adapt entry `pc + 0x2`, span `0x82`, exit `pc + 0x7f`, and widen
`MAYCHANGE` by the save-slot register (`R12`/`R13`/`R14`), preserving the
original allowed registers; all other statement terms are reverse-round-trip
checked. Variant objects are 1,480 B and answers 250,286 B (`CMADD_NO_BOUND_SPAN`
plus the widened frame).

## 5. Sequential kernel sweep (final frozen engine)

`research/experiments/xcii692/sweep-freeze.json` records base `150ee71`, the
final release digests, `Cargo.lock` `1df1d98a…`, `frozen.json` `420c538d…`,
both artifact blobs, baseline `316f7887…`/249,701 B, `mem_guard` 30G and the
8G/900 s caps. Each variant was run one at a time through
`tools/cap.sh --timeout 900 8G -- tools/sealed_capture.sh --task
x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --arch x86 --statement <abs query>
--library-dir .bench/xcii34/gen --object <abs object> --answer <abs answer>
--exec-ctor X86_MK_CORE_EXEC_RULE --cap 8G --timeout 900 --workdir <abs>`.

Command and progress:

```console
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii692/sessions.jsonl \
    python3 research/experiments/xcii692/run_sweep.py --max 4
sweep: freeze ok emit_x86=74c8c699cbb15f24f59e1f4fd2edab1b3fca53bcfc86cdca456fc66b826a023e Cargo.lock=1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1 rev=150ee7190416
[  1/8] register_permutation     000 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ConclusionMismatch 123.3s
[  2/8] register_permutation     001 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ConclusionMismatch 122.8s
[  3/8] register_permutation     002 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ConclusionMismatch 123.6s
[  4/8] register_permutation     003 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ConclusionMismatch 124.2s
sweep: freeze unchanged after run
stop: stopped after 4/8 variants
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii692/sessions.jsonl \
    python3 research/experiments/xcii692/run_sweep.py --max 4
sweep: freeze ok emit_x86=74c8c699cbb15f24f59e1f4fd2edab1b3fca53bcfc86cdca456fc66b826a023e Cargo.lock=1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1 rev=150ee7190416
[  5/8] register_permutation     004 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ConclusionMismatch 123.8s
[  6/8] register_permutation     005 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ConclusionMismatch 123.8s
[  7/8] register_permutation     006 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ConclusionMismatch 121.8s
[  8/8] register_permutation     007 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ConclusionMismatch 124.7s
sweep: freeze unchanged after run
counts: {"register_permutation": {"capped": 0, "compile_or_link_failed": 0, "emitted": 8, "kernel_checked": 8, "kernel_not_checked": 0, "no_verdict": 0, "not_emitted": 0, "not_run": 0, "residual_goals": 0, "tactic_failed": 0, "total": 8}}
overall: {"capped": 0, "compile_or_link_failed": 0, "emitted": 8, "kernel_checked": 8, "kernel_not_checked": 0, "no_verdict": 0, "not_emitted": 0, "not_run": 0, "residual_goals": 0, "tactic_failed": 0, "total": 8}
pass_rates: {"overall": {"emitted_over_total": "8/8", "emitted_percent": 100.0, "kernel_checked_over_emitted": "8/8", "kernel_checked_over_emitted_percent": 100.0, "kernel_checked_over_total": "8/8", "kernel_checked_over_total_percent": 100.0}, "register_permutation": {"emitted_over_total": "8/8", "emitted_percent": 100.0, "kernel_checked_over_emitted": "8/8", "kernel_checked_over_emitted_percent": 100.0, "kernel_checked_over_total": "8/8", "kernel_checked_over_total_percent": 100.0}}
admission_class_counts: {"ConclusionMismatch": 8}
stop: completed all 8 variants
```

Per-variant exact results (`variant-manifest.json`; all `object_bound=true`,
`status=checked`, `hyp=0`, `frees=0`, `axiom_mask=1,2,3`, `admission_class=ConclusionMismatch`):

| idx | roles i/h/r | slot | object sha256 (prefix) | answer sha256 (prefix) | verdict line |
|---:|---|---|---|---|---|
| 000 | r11/r14/r10 | r14 | `c0b890f3346f` | `2221a1abca9e` | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=166cad466d0e2fcd55171f5dff42e2b26164e0e274bca2f0aedd72f41b962e1a hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=c0b890f3346f14a11df62375794188e9a4f7143e94f280cb4d307482ab2e16a4` |
| 001 | r10/r14/r11 | r14 | `35a924235e1a` | `2a11bc3c541b` | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=166cad466d0e2fcd55171f5dff42e2b26164e0e274bca2f0aedd72f41b962e1a hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=35a924235e1a2cd4dc7465d124f41babd47c07301de9091d77ecc2ee18c55d72` |
| 002 | r14/r10/r11 | r14 | `8f7b770dd5bd` | `5bcad66ab829` | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=166cad466d0e2fcd55171f5dff42e2b26164e0e274bca2f0aedd72f41b962e1a hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=8f7b770dd5bd2eb8ae1b1b369ed87e0a071d08ffcbec5e806f809f0add464f5e` |
| 003 | r11/r12/r10 | r12 | `590086ab4921` | `db0d0ff21f4b` | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=99fbbdda0130c9bd5ce03b76f49738156437e0631a8fdfdc42900da4e6f20b79 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=590086ab4921f777d1b3ae20525fccd2acdfeea6d84a7e86ac2d9a05293e255e` |
| 004 | r13/r11/r10 | r13 | `a2c89ae45996` | `bf33ffa49f2e` | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=e652cd0d2285789da9a0183c0753c9682c4356be54bffb7053a909132d721afe hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=a2c89ae45996033681d6092c47432c6c4da97149595d147ac83178fb72be570f` |
| 005 | r11/r10/r12 | r12 | `504fae2f7fb8` | `c4de7cbf15b9` | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=99fbbdda0130c9bd5ce03b76f49738156437e0631a8fdfdc42900da4e6f20b79 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=504fae2f7fb8e23682c4b679dfb15cf2f076c78b2818cec269744bff9a25ce92` |
| 006 | r11/r10/r14 | r14 | `1d8400788c17` | `f07ae280e38e` | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=166cad466d0e2fcd55171f5dff42e2b26164e0e274bca2f0aedd72f41b962e1a hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=1d8400788c17d8eb88f595c0fc76bb4034e0664f63f185d36c9842604d6a2e4e` |
| 007 | r10/r12/r11 | r12 | `24347092d5d7` | `dd1909c666ff` | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=99fbbdda0130c9bd5ce03b76f49738156437e0631a8fdfdc42900da4e6f20b79 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=24347092d5d705001fc1ebb210d4630488e1adddcaf880bf99064eaaf8c39a04` |

Exact residuals: none (`residual_goals=0`, `tactic_failed=0`). Each kernel
process cap line reports `rc=0` (e.g. variant 000: `cap.sh: group=3891672 rc=0
sampled_group_peak_rss_kb=365028 max_process_vmhwm_kb=365028 elapsed_s=109.588`);
the outer adjudicator `rc=5` cap lines are the expected `sealed: REFUSED:
adjudicator rejected the capture` identity refusal, not a proof failure. The
exact rejection line is the same form on all 8:
`Rejection: ConclusionMismatch { expected: "ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e", found: <variant conclusion> }`.
The independently prepared `expected-statements.csv` row remains the original
task statement digest; it was not edited. The kernel verdict is bound to each
variant's own object (`object_bound=true`), with `hyp=0`, `frees=0`,
`axiom_mask=1,2,3`; `ConclusionMismatch` is the expected identity refusal for
an adapted statement, not a failing proof.

**Rates and grouping:** emitted **8/8 (100%)**; kernel checked/emitted **8/8
(100%)**; kernel checked/total **8/8 (100%)**; not-emitted 0; capped 0;
distinct answer hashes **8** (all groups size 1):
`2221a1ab…`, `2a11bc3b…`, `5bcad66a…`, `db0d0ff2…`, `bf33ffa4…`,
`c4de7cbf…`, `f07ae280…`, `dd1909c6…`.

## 6. Verification

```console
$ ... cargo test --offline --test tools_arith_derive cmadd
running 10 tests
test the_typed_cmadd_operators_reproduce_the_committed_answer ... ok
test xcii665_cmadd_late_adc_preserves_destination_limb_steps ... ok
test the_cmadd_register_roles_and_expansion_refuse_ambiguous_or_missing_roles ... ok
test the_cmadd_kept_read_frame_is_derived_and_widens_for_r12_r15 ... ok
test the_cmadd_code_span_bound_follows_the_decoded_statement_span ... ok
test the_cmadd_register_roles_decode_from_the_original_and_xcii655_permuted_objects ... ok
test the_live_cmadd_route_sums_both_phases_through_the_verified_stored_limb_front ... ok
test xcii663_cmadd_order_roles_decode_zeroing_and_reordered_objects ... ok
test the_cmadd_route_refuses_a_token_only_or_perturbed_typed_closure ... ok
test xcii655_cmadd_register_permutations_emit_with_their_decoded_roles ... ok
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 176 filtered out; finished in 1.27s
$ ... cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.5.6 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 6.74s
cap.sh: group=3861141 rc=0 sampled_group_peak_rss_kb=3395296 max_process_vmhwm_kb=1618776 elapsed_s=6.792
$ ... cargo test --offline --no-fail-fast
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.03s
cap.sh: group=3947109 rc=0 sampled_group_peak_rss_kb=505728 max_process_vmhwm_kb=477088 elapsed_s=33.923
TEST_RC=0
$ ... python3 -m unittest discover -s tests -p 'test_*.py'
Ran 117 tests in 17.463s
OK
cap.sh: group=3957916 rc=0 sampled_group_peak_rss_kb=217200 max_process_vmhwm_kb=234348 elapsed_s=17.517
$ python3 research/experiments/xcii692/test_generator.py
Ran 12 tests in 0.228s
OK
$ python3 tools/proof_access.py status
"locked": true, "mode": "0000" for `.bench/s2n-bignum/x86/proofs` and `.bench/ml_files`
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

## 7. Changed files

New files: `src/tools/arith_derive/cmadd_frame.rs`;
`research/experiments/xcii692/{generate_cmadd_variants.py,run_sweep.py,test_generator.py,generator-manifest.json,variant-manifest.json,sweep-freeze.json}`;
two content-addressed blobs
`research/sealed/artifacts/sha256/65b56baf…9fc0.xz` (1,762,228 B, mode 644)
and `research/sealed/artifacts/sha256/74c8c699…023e.xz` (1,786,968 B, mode
644); this receipt. Modified tracked files:
`src/tools/arith_derive/cmadd.rs`, `src/tools/arith_derive/mod.rs`,
`src/tools/emit.rs`, `tests/tools_arith_derive.rs`, `research/sealed/frozen.json`,
`research/axis-a/current-emission.csv`, the six
`research/axis-a/construction-records/*.construction.json` identity hash
updates plus `hand-choices.csv`, `research/CLAIMS.md`, `research/DASHBOARD.md`,
`research/dashboard.json`. `research/axis-a/evidence-dimensions.csv`,
`research/axis-a/coverage.csv`, canonical coverage/ledger cells, `TODO.md`,
decisions, historical receipts/experiment dirs, and the locked proof tree were
not edited. Scratch under `.bench/xcii692/**` is git-ignored.

## 8. Honesty and limits

- **Fresh seed exposed:** seed `6921`, the 24 fresh register assignments, the 8
  selected objects and all emitted answers are development-exposed by this run;
  they are no longer blind or held-out. No blind, coverage, official pass@1 or
  independent-synthesis claim is made. This is a same-algorithm
  register-role/frame generality probe with a specification adaptation, not
  coverage of all possible schedules.
- **Statement adaptation:** for a widened 2-byte `push r12–r15` save slot the
  post-push entry must be `pc + 0x2` (the frozen original entry `pc + 0x1`
  lands inside the 2-byte instruction and causes `X86_CONV`'s `tryfind`
  failure); the span/exit layout tokens and the `MAYCHANGE` register list are
  also adapted (sound superset preserving all original allowed registers).
  All other statement terms are unchanged and reverse-round-trip checked.
  Because the adapted conclusion differs from the original task conclusion,
  the independent adjudicator records `ConclusionMismatch` on all 8; the
  kernel verdict itself is `status=checked hyp=0 frees=0 axiom_mask=1,2,3`
  bound to each own object.
- **Sweep repeat disclosure:** an earlier sweep under the immediately preceding
  rebuild also produced 8/8 kernel-checked; after the compatibility-path
  error-ordering fix changed the release binary digest, the freeze was redone
  and all 8 variants were re-run once each under the final frozen digest
  (`74c8c699…`). No variant was cherry-picked or selectively rerun.
- No coverage row, proof row, synthesis claim, or safety certification is
  added. The proof tree remains locked and the exposure log remains 0 lines.
- `tools/marginal_cost.py` may drift after adding this receipt footer; the
  orchestrator handles post-commit refresh as noted in the brief.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=133 elapsed_s=5019.297 max_session_s=244.570 nonzero_rc=20
<!-- END TEKMERION_HARNESS_SESSIONS -->
