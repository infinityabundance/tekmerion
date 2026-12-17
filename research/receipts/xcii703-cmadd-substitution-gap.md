# XCII.703 — cmadd instruction-substitution gap: generic decoder fixes, refreeze, re-emission and sealed kernel sweep (T11.112.5)

- **Date:** 2026-12-17
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`
- **Base commit:** `c9d9572e3a3db0d9ea43a86dd272acb5c439cada` (short `c9d9572e`)
- **State at write time (`tools/receipt_state.sh`):**
  `base=c9d9572e3a3db0d9ea43a86dd272acb5c439cada branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty`
- **Deliverable:** root-cause and generically fix the XCII.691 cmadd instruction-substitution gap (5/8 variants refused at close, 1 residual), add focused Rust tests, rebuild/refreeze the sealed engine, re-emit the 8 XCII.691 substitution variants in a new experiment directory, run a sequential capped sealed kernel sweep, and record the result. Fresh seed 6923 is **not** run here; T11.112.5 remains open for it.
- **Result in one line:** all 5 refusals and the 1 residual are fixed generically without task-id/modulus/register/literal branching; all 8 XCII.691 substitution variants now emit under the new frozen engine (`emit` `04f3aac9…` 6,136,960 B; `emit_x86` `7c916d32…` 6,282,952 B; frozen `144f28c7…`), and all 8 are kernel-checked sequentially with `status=checked hyp=0 frees=0 axiom_mask=1,2,3` and object binding (adjudicator rejects only with the expected `ObjectMismatch`/`ConclusionMismatch` because the expected object/statement digests are the original task's); 0 caps fired, 0 residual, 8/8 emitted; baseline `316f7887…`/249,701 B and 30/30 regression unchanged.

These variants are **development-exposed**, not held-out; no held-out, generalisation or coverage claim is made. No human proof file was read; the proof tree was never opened. Scratch is under the git-ignored `.bench/xcii703/**`.

## 1. Root cause and generic fixes

The 8 XCII.691 objects and layout-adapted queries were reused byte-for-byte
(`research/experiments/xcii691/generator-manifest.json`; object/query hashes
re-verified by `reemit_variants.py`). `objdump -d -M intel` addresses below
include the 4-byte leading `endbr64` that the emitter strips; the decoded
(emitter) address is the shown address minus 4.

| # | XCII.691 substitution (decoded object diff) | XCII.691 result | Root cause | Generic fix |
|---|---|---|---|---|
| 000 | `inc r10` → `lea r10,[r10+0x1]` at objdump `0x67` (stripped `0x63`, tail preamble) | emitted/checked (`abe501bd…`) | already supported by the generic x86 `lea` handler in this path | no new refusal path; re-emitted identically |
| 001 | `mov r11d,0` → `mov r11,0` at `0x61` (stripped `0x5d`) | emitted/checked (`abe501bd…`) | already supported (`MoveZero` canonical 64-bit zero) | re-emitted identically |
| 002 | `test rcx,rcx` → `and rcx,rcx` at `0x12` (stripped `0xe`, preamble guard test) | refused: `the cmadd preamble step at address 0xe ("and") is not a supported role` | `cmadd_classify_preamble` accepted only the `test`/`testq` spellings | accept 64-bit `and r,r` (not immediate zero) as `Test`: it writes the same value and identical ZF/SF/PF/CF/OF as `test r,r` (AF undefined in both) |
| 003 | `inc r10` → `lea r10,[r10+0x1]` at `0x73` (stripped `0x6f`, tail loop back edge) | refused: `the tail cmadd phase does not advance the principal index register R10` | x86 `counter_update` recognised only `inc`/`dec`; the tail phase's `lea` was not seen as an induction update, so `tail_uses_i` failed | new `shape::x86_unit_induction` recognises `inc`/`dec` and `lea reg,[reg±1]` (same 64-bit register base/dest, no index, ±1 displacement); `counter_update` and `cmadd_induction_updates`/`cmadd_classify_body` use it |
| 004 | `inc r10` → `lea r10,[r10+0x1]` at `0x4c` (stripped `0x48`, principal loop body) | refused: `the principal cmadd phase has no secondary induction register` | same `counter_update` gap; `analyze_loop` never recorded the principal `lea` as the secondary induction register | same `x86_unit_induction` fix; `cmadd_classify_body` classifies `lea r10,[r10+1]` as `IncI` |
| 005 | `xor r11,r11` → `and r11,0x0` at `0xf` (stripped `0xb`, preamble `ZeroH`) | refused: `the cmadd preamble step at address 0xb ("and") is not a supported role` | `decode_zeroing_step` accepted only `xor`/`mov`, not `and r,0`; also the generic stepping wrote `word_and x (word 0)` without a normalizer | add `ZeroingIdiom::AndZero` (`and/andq r,0`, writes CF=0) and `SelfSub` (`sub/subq r,r`, CF=0) with canonical alias equivalence; `cmadd_kept_read_normalizers` selects `WORD_AND_0` only when a decoded 64-bit `and r,0` is present, and `cmadd_library_with_frame_and_normalizers_from_repo` adds `REWRITE_RULE[WORD_AND_0]` to the kept-read assumption and adds the `WORD_AND_0` conjuncts to `extra_word_CONV` |
| 006 | `sub rdx,rbx` → `neg rbx` at `0x3f` (stripped `0x3b`) + `add rdx,rbx` at `0x42` (stripped `0x3e`), principal body | refused: `the decoded add/sub-with-carry step is not a two-operand digit sum` / phase 0 does not lift | (a) the role decoder required a single `sub rdx,r` step and fixed 10-instruction body; (b) in `lift_body_events`, `neg` (one source) was refused as a non-two-operand digit sum, and the existing materialised-mask fold only handled the `-c` mask (`sub d, mask`), not the positive carry `c` produced by `neg` of that mask and consumed by `add d, c` | (a) `cmadd` recognises `neg r` as borrow producer and `add rdx,r` as its paired consumer; roles record `body_len` and `body_sub_pair_add`, require the pair to be adjacent/ordered and allow 11 steps only for the pair; (b) `lift_body_events` tracks `positive_carries` for `neg` of a materialised `sbb r,r` mask with dead CF, and folds a consuming `add d, r` into a typed `Form::Add` equation with the materialised carry as `carry_in`; live CF or a non-add consumer is refused with `UnsupportedShape`; the tactic template gets `@@CMADD_BODY_FINAL_S@@` (body length) and `@@CMADD_BODY_SUB_REL_PREP@@` (adjacent pair relation prep) |
| 007 | `test rdi,rdi` → `and rdi,rdi` at `0x58` (stripped `0x54`, tail test) | emitted with old answer (`316f7887…`) then kernel residual: `CMADD_M1_R1_FAIL: Failure("mk_comb: types do not agree")`, `CMADD_M1_R2_FAIL: Failure("ACCEPT_TAC")`, `CMADD_R1_FAIL`, `CMADD_R2_FAIL`, `===RESIDUAL===` | `and rdi,rdi` writes `word_and x x` where `test` writes nothing; the kept-read simulation did not normalise `word_and x x` back to `x`, so the typed read/step types diverged | `cmadd_kept_read_normalizers` selects `WORD_AND_REFL` for decoded 64-bit `and r,r` (and `WORD_SUB_REFL` for `sub r,r`); the library kept-read assumption becomes `ASSUME_TAC (REWRITE_RULE[WORD_AND_REFL] th'') regs THEN`; the same normalizer covers both 002 and 007 |

No task-id, modulus, object-path or fixed-register assumptions were added. The
canonical object decodes to an empty normalizer list, so the original emitted
answer is byte-identical (`316f7887…`/249,701 B). The normalizers are selected
only from decoded instruction forms after checking 64-bit width; 32-bit
aliases, non-zero immediates, different-register `and`, non-equivalent `sub`,
and live-flag/live-clobber cases still refuse (covered by tests below).

### Changed files

Source and tests:

- `src/tools/arith_derive/state_transition.rs` — `ZeroingIdiom::{AndZero,SelfSub}`, `clears_carry()`/`reads_destination()`, zeroing decoder/relation updates, unit tests.
- `src/tools/shape.rs` — `x86_unit_induction` + `counter_update` delegation, unit test.
- `src/tools/arith_derive/cmadd.rs` — preamble `and r,r` test role, body `neg`/`add` borrow pair, `lea` induction, `CmaddOrderRoles::{body_len,body_sub_pair_add}`, `cmadd_kept_read_normalizers`, normalizer-aware library/answer assembly, new substitution tests; existing structure literals updated in tests.
- `src/tools/arith_derive/lift.rs` — `positive_carries` fold for `neg` of materialised carry mask, refusal guards, new positive-carry tests.
- `src/tools/arith_derive/mod.rs` — re-export new cmadd functions.
- `src/tools/emit.rs` — thread normalizers from decoded steps into tactic assembly.
- `tools/cmadd_tactic_template.ml` — body-final-state placeholder, adjacent-pair relation prep, zeroing-rewrite placeholder (canonical expansion still `ASM_REWRITE_TAC[]`).
- `tests/tools_arith_derive.rs` — update existing `CmaddOrderRoles`/`CmaddTacticParams` literals for the new typed fields.

Engine/evidence changes (identity-only or derived; see §§2–4):

- `research/sealed/frozen.json` (new release engine digests), new `research/sealed/artifacts/sha256/04f3aac9….xz` and `7c916d32….xz` (mode 644, < 8 MiB).
- `research/axis-a/current-emission.csv`, `research/axis-a/evidence-dimensions.csv` (refreshed; 0 row changes), `research/axis-a/construction-records/*.construction.json` + `hand-choices.csv` (identity-only source hashes), `research/DASHBOARD.md`, `research/dashboard.json`, `research/CLAIMS.md`.
- `research/experiments/xcii703/reemit_variants.py`, `run_sweep.py`, `reemit-manifest.json`, `variant-manifest.json`, `sweep-freeze.json`.
- This receipt; `TODO.md` T11.112.5 sub-note only; `research/axis-a/marginal-cost.{json,md}` committed separately if changed.

## 2. Release build, deterministic refreeze and artifacts

Resource preflight before the release build:

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          59          48           1          12          66
Swap:            125           8         117
$ tools/mem_guard.sh --cap 6G
mem_guard: available_gb=66 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=22 chosen_gb=6 verdict=allow reason=ok
$ df -h .
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.2T  113G  92% /mnt/1tb_kingston
```

Release build (capped 6G, `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0`):

```console
$ ... tools/cap.sh --timeout 3600 6G -- cargo build --release --offline
cap.sh: preflight memory available_gb=66 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
   Compiling tekmerion v0.5.6 (/mnt/1tb_kingston/Tekmerion)
    Finished `release` profile [optimized] target(s) in 1m 15s
cap.sh: group=494026 rc=0 sampled_group_peak_rss_kb=2187452 max_process_vmhwm_kb=2283468 elapsed_s=75.565
```

After rebuild:

```console
$ sha256sum target/release/emit target/release/emit_x86 Cargo.lock
04f3aac95a6333fc807150b04dd975b718ee6a6c286ea381409eca8229ee1feb  target/release/emit
7c916d3214292b61481e46d2f8bbd2f5568ca350cda5babe3b5fa9175b3bb425  target/release/emit_x86
1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1  Cargo.lock
$ stat -c '%s %n' target/release/emit target/release/emit_x86 Cargo.lock
6136960 target/release/emit
6282952 target/release/emit_x86
2392 Cargo.lock
```

(The previous frozen engine was `emit` `60ded2b7…` 6,116,888 B and `emit_x86`
`9a07c3db…` 6,253,368 B; `Cargo.lock` is unchanged.)

Two deterministic freeze runs:

```console
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/freeze_sealed_engine.py --out .bench/xcii703/frozen_run1.json
cap.sh: preflight memory available_gb=66 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
freeze_sealed_engine: wrote .bench/xcii703/frozen_run1.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=497195 rc=0 sampled_group_peak_rss_kb=29300 max_process_vmhwm_kb=37036 elapsed_s=0.069
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/freeze_sealed_engine.py --out .bench/xcii703/frozen_run2.json
cap.sh: preflight memory available_gb=66 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
freeze_sealed_engine: wrote .bench/xcii703/frozen_run2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=497257 rc=0 sampled_group_peak_rss_kb=29340 max_process_vmhwm_kb=37080 elapsed_s=0.068
$ cmp .bench/xcii703/frozen_run1.json .bench/xcii703/frozen_run2.json && echo byte_identical=yes
byte_identical=yes
$ sha256sum .bench/xcii703/frozen_run1.json .bench/xcii703/frozen_run2.json research/sealed/frozen.json
144f28c7dc86ccd0ffbbee8a7f9298e0e665aa3c465c18083db29264364a2f4d  .bench/xcii703/frozen_run1.json
144f28c7dc86ccd0ffbbee8a7f9298e0e665aa3c465c18083db29264364a2f4d  .bench/xcii703/frozen_run2.json
fdc95cc17c65d3bfbc2aaefe7c5de1051a96981c4017456f80a154a03467b649  research/sealed/frozen.json
$ cp .bench/xcii703/frozen_run1.json research/sealed/frozen.json
```

A structural comparison of the old and new `frozen.json` shows the only
changed field is the two-entry `engine_binaries` list (`emit` 60ded2b7→04f3aac9,
6,116,888→6,136,960 B; `emit_x86` 9a07c3db→7c916d32, 6,253,368→6,282,952 B);
dependencies, kernel library and HOL fields are unchanged.

Artifact store/verify (additive; old blobs remain):

```console
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/frozen_artifact.py store --manifest research/sealed/frozen.json
store: emit digest=04f3aac95a6333fc807150b04dd975b718ee6a6c286ea381409eca8229ee1feb uncompressed=6136960 stored=1770252 path=research/sealed/artifacts/sha256/04f3aac95a6333fc807150b04dd975b718ee6a6c286ea381409eca8229ee1feb.xz
store: emit_x86 digest=7c916d3214292b61481e46d2f8bbd2f5568ca350cda5babe3b5fa9175b3bb425 uncompressed=6282952 stored=1797840 path=research/sealed/artifacts/sha256/7c916d3214292b61481e46d2f8bbd2f5568ca350cda5babe3b5fa9175b3bb425.xz
store=ok stored=2 total_store_bytes=48758772 budget_bytes=20971520
$ chmod 644 research/sealed/artifacts/sha256/*.xz
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json
verify: emit ok digest=04f3aac95a6333fc807150b04dd975b718ee6a6c286ea381409eca8229ee1feb bytes=6136960 stored=1770252 path=research/sealed/artifacts/sha256/04f3aac95a6333fc807150b04dd975b718ee6a6c286ea381409eca8229ee1feb.xz
verify: emit_x86 ok digest=7c916d3214292b61481e46d2f8bbd2f5568ca350cda5babe3b5fa9175b3bb425 bytes=6282952 stored=1797840 path=research/sealed/artifacts/sha256/7c916d3214292b61481e46d2f8bbd2f5568ca350cda5babe3b5fa9175b3bb425.xz
verify=ok artifacts=2 store=research/sealed/artifacts
```

New blobs: 1,770,252 B and 1,797,840 B, both mode 644 (both < 8,388,608 B).

Baseline cmadd answer with the new frozen release emitter:

```console
$ target/release/emit_x86 --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --query .bench/xcii522/cmadd.statement.txt --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o --mode answer --out .bench/xcii703/baseline_original.answer
wrote .bench/xcii703/baseline_original.answer mode=answer task=x86.bignum_cmadd.BIGNUM_CMADD_CORRECT entry=0 last=41 neg=false accumulate=[] bytes=249701
$ sha256sum .bench/xcii703/baseline_original.answer
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/xcii703/baseline_original.answer
$ stat -c '%s %n' .bench/xcii703/baseline_original.answer
249701 .bench/xcii703/baseline_original.answer
```

Debug emitters rebuilt and 30-case regression:

```console
$ CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 6G -- cargo build --offline --bin emit --bin emit_x86
    Finished `dev` profile [unoptimized] target(s) in 2.28s
$ sha256sum target/debug/emit target/debug/emit_x86
4e6a3ffadb23fc746b60267fa8930b3e2b5661744f946937db6989f95aab987b  target/debug/emit
3d1179584712f43e342cb8dbdcc8591a0d6357617177da6edb4d6aa581b68b5d  target/debug/emit_x86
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
```

## 3. Census and derived identity refresh

Before copy `.bench/xcii703/emission-before.csv`; 279-row census command:

```console
$ ... tools/cap.sh --timeout 3600 6G -- python3 tools/emission_census.py --tasks-file .bench/xcii700/tasks.txt --spent-manifest .bench/xcii558/spent-arm-demont.json --spent-manifest research/axis-a/disclosed-development-allowlist.json --out research/axis-a/current-emission.csv
wrote research/axis-a/current-emission.csv rows=279
compiler_revision c9d9572e3a3db0d9ea43a86dd272acb5c439cada
emitter_source_sha256 03fdfebfe49df37e5a50ef1af395672bc2d7546f86eac131db190f59424cc926
...
```

Before/after comparison:

```text
before_rows 279
after_rows 279
task_order_identical True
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
x86.bignum_cmadd.BIGNUM_CMADD_CORRECT emitted=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 audit=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 matches=yes
x86.bignum_madd.BIGNUM_MADD_CORRECT emitted=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927 audit=1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278 matches=no
```

Identity-only changes: emitted/audit/matches rows are unchanged; this time
`compiler_revision` (HEAD advanced c9d9572e), `emitter_sha256`,
`emitter_bytes_sha256` and `emitter_source_sha256` changed on all 279 rows
because the source/emitter changed.

Construction-record source hashes were refreshed identity-only (no prose,
decision or count change):

- `.bench/xcii700/refresh_construction_record_hashes.py`: `updated_records 5`
  for `src/tools/emit.rs` old `d2fe0861317dc218fd85f653416f6a060c55a5e2da005e42807980d216a4411d`
  → new `acb8109e79814a861fe83f243205217a23138499539ce27604a5b2bb02158c38`
  (the 5 records that list `emit.rs` as evidence); regenerated `hand-choices.csv`.
- `.bench/xcii703/refresh_cmadd_record_hashes.py`: `updated_records 1` for
  `x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json`:
  `tools/cmadd_tactic_template.ml` old `b1c7391becbac3f70964692104fb1ddd22b8e51d2402b1aafdb76e38a477d1b2`
  → new `72bed238b36daeae5dd2ebd879bb304359904801c11e34e4e12104e750ad35ed`;
  `src/tools/arith_derive/cmadd.rs` old `459a53a85c9637fe381ee2edf99cfc8aba25e66c9309cfc34de3a22536ec7b3c`
  → new `1c6c4bf336a329ad01dfbc461d56065ee104ecd4f316e5df9561336efce107f0`;
  record sha256 `21c1055d61a6108aa602f1177349f718efcd486748c90b8ccd50b59bb4dc9fd3`;
  regenerated `hand-choices.csv`.

Checks after the record refresh (all capped 6G, rc=0):

```console
$ ... python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 279
  changed 0
  emitter_source_sha256 03fdfebfe49df37e5a50ef1af395672bc2d7546f86eac131db190f59424cc926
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
research_dashboard: wrote research/DASHBOARD.md (25378 bytes), research/dashboard.json (42680 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
$ ... python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
```

## 4. XCII.703 re-emission and sequential sealed kernel sweep

New experiment files: `research/experiments/xcii703/reemit_variants.py`,
`run_sweep.py`, `reemit-manifest.json`, `variant-manifest.json`,
`sweep-freeze.json`. The XCII.691 objects/queries were reused unchanged; no
XCII.691 artifact was overwritten.

Re-emission with the final frozen `target/release/emit_x86`:

```console
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii703/sessions.jsonl \
    tools/cap.sh --timeout 600 6G -- python3 research/experiments/xcii703/reemit_variants.py
[000] rc=0 emitted=True bytes=250286 sha=abe501bd73a12c2613fc48801715f1551cc8ea5e3038836846c1298f79a80891 kind=inc_to_lea
[001] rc=0 emitted=True bytes=250286 sha=abe501bd73a12c2613fc48801715f1551cc8ea5e3038836846c1298f79a80891 kind=mov32_zero_to_mov64
[002] rc=0 emitted=True bytes=249731 sha=42a21326e87856ba1687f02cc0af57ee5c50532b724af011510a0378dda20e29 kind=test_to_and
[003] rc=0 emitted=True bytes=250286 sha=686dd611b5b780de58742d1d42c3f4c18ad633d5874bbea7a979f9b2841b2355 kind=inc_to_lea
[004] rc=0 emitted=True bytes=250286 sha=433dea83082b7854bfb48c12f990ef72d5a90cae1b7b841a553006a0104e8419 kind=inc_to_lea
[005] rc=0 emitted=True bytes=250408 sha=f96880a38fcb350c76896f1033606c6088512392cf85c7eb21b407d7d58625a3 kind=xor_to_and0
[006] rc=0 emitted=True bytes=250457 sha=a5f8fae45a347690a7edd86e238d87c0efdbb31af1af43f5be90f2dca9144436 kind=sub_to_neg_add
[007] rc=0 emitted=True bytes=249731 sha=42a21326e87856ba1687f02cc0af57ee5c50532b724af011510a0378dda20e29 kind=test_to_and
wrote research/experiments/xcii703/reemit-manifest.json emitted=8/8 freeze_unchanged=True
```

The sweep ran one variant at a time; before each variant `tools/mem_guard.sh --cap 8G`
and `free -g` were checked and recorded in `variant-manifest.json`; all eight
returned `verdict=allow` (available 64, 64, 63, 68, 68, 68, 68, 68 GB). Each
kernel used `tools/cap.sh --timeout 900 8G -- tools/sealed_capture.sh ...`
with `--cap 8G --timeout 900`; no cap fired; the frozen digests were checked
before and after (`freeze_unchanged=True`). Command used for every variant:

```text
$ tools/cap.sh --timeout 900 8G -- tools/sealed_capture.sh \
    --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --arch x86 \
    --statement <abs .bench/xcii691/query/instruction_substitution_00X.query> \
    --library-dir .bench/xcii34/gen \
    --object <abs .bench/s2n-bignum/x86/generic/bignum_cmadd_xcii691_instruction_substitution_00X.o> \
    --answer <abs .bench/xcii703/answer/instruction_substitution_00X.answer> \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 8G --timeout 900 \
    --workdir <abs .bench/xcii703/sealed_instruction_substitution_00X>
```

Sweep output:

```console
$ python3 research/experiments/xcii703/run_sweep.py
sweep: ledger=.bench/xcii703/sessions.jsonl records_before=78
sweep: freeze ok rev=c9d9572e3a3d frozen=144f28c7dc86
[01/08] instruction_substitution_000 checked hyp=0 frees=0 mask=1,2,3 bound=True adm=ConclusionMismatch 122.7s
[02/08] instruction_substitution_001 checked hyp=0 frees=0 mask=1,2,3 bound=True adm=ConclusionMismatch 122.5s
[03/08] instruction_substitution_002 checked hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 121.5s
[04/08] instruction_substitution_003 checked hyp=0 frees=0 mask=1,2,3 bound=True adm=ConclusionMismatch 123.0s
[05/08] instruction_substitution_004 checked hyp=0 frees=0 mask=1,2,3 bound=True adm=ConclusionMismatch 123.0s
[06/08] instruction_substitution_005 checked hyp=0 frees=0 mask=1,2,3 bound=True adm=ConclusionMismatch 122.0s
[07/08] instruction_substitution_006 checked hyp=0 frees=0 mask=1,2,3 bound=True adm=ConclusionMismatch 123.3s
[08/08] instruction_substitution_007 checked hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 122.5s
sweep: freeze unchanged after run: True
counts: {"capped": 0, "emitted": 8, "kernel_checked": 8, "not_run": 0, "residual_goals": 0, "run": 8, "tactic_failed": 0, "total": 8}
stop: completed all 8 variants
```

Per-variant verdict table (from `research/experiments/xcii703/variant-manifest.json`):

| # | substitution | object sha256 | answer sha256 / bytes | kernel status / hyp / frees / mask | object bound | adjudicator class | elapsed |
|---|---|---|---|---|---|---|---|
| 000 | `inc->lea` (tail pre) | `cedbeed26dbc469273f4a482f2a5a7507ee1c981dbbbb715054b4ebce8b24a9a` | `abe501bd…a80891` / 250,286 | checked / 0 / 0 / 1,2,3 | true | ConclusionMismatch | 122.7 s |
| 001 | `mov r11d,0 -> mov r11,0` | `ed7b74888e120d1a504ff80edadecc7b8dba10c2b96157770f9e04998acbbfe8` | `abe501bd…a80891` / 250,286 | checked / 0 / 0 / 1,2,3 | true | ConclusionMismatch | 122.5 s |
| 002 | `test rcx,rcx -> and rcx,rcx` | `580c999232f419dc4de780daf0eade80c3bbe6cdf6c30e61da596f5eddaceae8` | `42a21326…da20e29` / 249,731 | checked / 0 / 0 / 1,2,3 | true | ObjectMismatch | 121.5 s |
| 003 | `inc->lea` (tail tloop) | `0749312715ebf70ae107672486369ac3c18a7f8f01888800a16e6d1bd0e700f9` | `686dd611…841b2355` / 250,286 | checked / 0 / 0 / 1,2,3 | true | ConclusionMismatch | 123.0 s |
| 004 | `inc->lea` (principal) | `fa2b4cf16487e6b84f79b87e6efaa18d5b88ea55514d35e9486d99a9b2acf4e3` | `433dea83…4e8419` / 250,286 | checked / 0 / 0 / 1,2,3 | true | ConclusionMismatch | 123.0 s |
| 005 | `xor r11,r11 -> and r11,0` | `d5b01e64524e0c14e71c14f32dd3de7fbc3a88e293f2c19875a3e8775abf74c1` | `f96880a3…8625a3` / 250,408 | checked / 0 / 0 / 1,2,3 | true | ConclusionMismatch | 122.0 s |
| 006 | `sub rdx,rbx -> neg rbx; add rdx,rbx` | `4c4092f10258197a7b8488a40a60f41380101fbb740052c7c9381ba55cfdb632` | `a5f8fae4…144436` / 250,457 | checked / 0 / 0 / 1,2,3 | true | ConclusionMismatch | 123.3 s |
| 007 | `test rdi,rdi -> and rdi,rdi` | `c3b8343784e0b538673dd0b8796504fd7c31599a2ff2f42e7bf923e65863b511` | `42a21326…da20e29` / 249,731 | checked / 0 / 0 / 1,2,3 | true | ObjectMismatch | 122.5 s |

Verdict lines for the checked variants (full values in `variant-manifest.json`):

```text
000: ===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=8ac10869f4124565e8e0e13cd710fddc2a656654dd42b7b70d26b421756963a4 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=cedbeed26dbc469273f4a482f2a5a7507ee1c981dbbbb715054b4ebce8b24a9a
001: ===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=8ac10869f4124565e8e0e13cd710fddc2a656654dd42b7b70d26b421756963a4 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=ed7b74888e120d1a504ff80edadecc7b8dba10c2b96157770f9e04998acbbfe8
002: ===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=580c999232f419dc4de780daf0eade80c3bbe6cdf6c30e61da596f5eddaceae8
003: ===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=8ac10869f4124565e8e0e13cd710fddc2a656654dd42b7b70d26b421756963a4 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=0749312715ebf70ae107672486369ac3c18a7f8f01888800a16e6d1bd0e700f9
004: ===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=8ac10869f4124565e8e0e13cd710fddc2a656654dd42b7b70d26b421756963a4 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=fa2b4cf16487e6b84f79b87e6efaa18d5b88ea55514d35e9486d99a9b2acf4e3
005: ===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=8ac10869f4124565e8e0e13cd710fddc2a656654dd42b7b70d26b421756963a4 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=d5b01e64524e0c14e71c14f32dd3de7fbc3a88e293f2c19875a3e8775abf74c1
006: ===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=310a6ff7171354526dda7f448d28e8733f755314a188a76cedfb31aa2c853d3d hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=4c4092f10258197a7b8488a40a60f41380101fbb740052c7c9381ba55cfdb632
007: ===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=c3b8343784e0b538673dd0b8796504fd7c31599a2ff2f42e7bf923e65863b511
```

The adjudication rejection lines are the expected task-identity rejections
because the expected object/statement digests remain those of the original
task (`expected_object_sha256=88cf174a…`, `expected_statement_sha256=ee62603c…`):

```text
000/001/003/004/005/006: Rejection: ConclusionMismatch { expected: "ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e", found: "8ac10869f4124565e8e0e13cd710fddc2a656654dd42b7b70d26b421756963a4" }  (006 found "310a6ff7…")
002/007: Rejection: ObjectMismatch { expected: "88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1", found: "<variant object sha>" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

Kernel cap lines (inner) all `rc=0`, elapsed 107.8–109.4 s, RSS ~363–370 MB;
outer capped command all `rc=5` (adjudicator refusal by design), no timeout /
cap. Ledger `.bench/xcii703/sessions.jsonl` went 78 → 110 records; no cap fired.

## 5. Validation

Rust unit/integration tests (capped 6G):

```console
$ ... tools/cap_cargo.sh --timeout 1200 6G -- cargo test --offline --no-fail-fast
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.11s
(overall: 2567 passed; 0 failed; 9 ignored; rc=0; log .bench/xcii703/cargo_test.log)
```

Focused tests added/updated and run:

```text
substitution_tests (4 tests: preamble test/and, body lea/neg/add, induction
  updates, normalizer selection incl. 32-bit/non-zero/other-register refusals) ... ok
shape x86_unit_induction (accepts inc/dec/unit lea, refuses non-unit/indexed/
  mismatched/alias forms) ... ok
positive_carry_tests (2 tests: neg of materialised mask folds; live-CF and
  non-add consumer refused) ... ok
zeroing_ (8 tests incl. new AndZero/SelfSub decode/refusal cases) ... ok
evidence_lifecycle (26 tests, after identity-only construction hash refresh) ... ok
```

Clippy:

```console
$ ... tools/cap_cargo.sh --timeout 1200 6G -- cargo clippy --offline --all-targets -- -D warnings
cap.sh: preflight memory available_gb=67 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
    Finished `dev` profile [unoptimized] target(s) in 0.02s
cap.sh: group=589386 rc=0 sampled_group_peak_rss_kb=80976 max_process_vmhwm_kb=55032 elapsed_s=0.068
```

Python unittest (after the derived-output refresh; the earlier run failed only
`test_committed_artifacts_are_fresh_and_deterministic` because the
`current-emission.csv`-derived marginal-cost outputs had not yet been
regenerated, and passed after `python3 tools/marginal_cost.py`):

```console
$ ... tools/cap.sh --timeout 1800 6G -- python3 -m unittest discover -s tests -p 'test_*.py'
Ran 132 tests in 16.350s
OK
cap.sh: group=596389 rc=0 sampled_group_peak_rss_kb=186688 max_process_vmhwm_kb=234828 elapsed_s=16.407
```

`research_dashboard.py` was re-run after the TODO sub-note edit (the dashboard
includes the open-item text; sizes 25,378 / 42,680 bytes, check OK).
`python3 tools/marginal_cost.py` printed unchanged counts
(`accepted=279/898 windows=9 measured_receipts=33 measured_kernel_sessions=2195 measured_elapsed_s=93690.011 construction_linked_rows=5 unmeasured_rows=274 construction_records=7`)
and `--check` reported `check=ok`; because `marginal_cost` hashes committed HEAD
content, it was regenerated after the main commit and committed separately
(its output now records the new committed `current-emission.csv` and the
refreshed construction-record/hand-choices hashes; counts are unchanged).
`python3 tools/receipt_lint.py` reported `0 offender(s), 12 corrected receipt(s)`.
Final validation commands:

```text
$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=9 measured_receipts=33 measured_kernel_sessions=2195 measured_elapsed_s=93690.011 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
$ ... python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
```

## 6. Honesty and limits

- The substitution variants are **development-exposed** controls from
  XCII.691, not a fresh held-out sample. This receipt makes no held-out,
  generalisation or coverage claim, and does not alter the coverage ledger or
  accepted/unsupported counts (279/898, 233/46).
- Fresh seed 6923 is **not** run here and T11.112.5 remains open for it.
- The 8 kernel runs are `status=checked hyp=0 frees=0 axiom_mask=1,2,3` with
  object binding; the adjudicator's `ObjectMismatch`/`ConclusionMismatch` is
  expected because the sealed capture verifies against the original task's
  expected object and statement digests, exactly as in XCII.691. The kernel
  verdicts are reported as checked captures, not as task-admitted results.
- No task-id, modulus, object-specific literal or fixed-register branch was
  added. Equivalent forms are recognised only when the decoded operands/effects
  make them semantically equal; non-equivalent/ambiguous forms still refuse
  and are covered by tests.
- No human proof file was read and the proof tree was never accessed. Only
  sealed kernel captures for these 8 development-exposed substitution variants
  were run; no HOL proof build or fresh-seed run was performed.
- All heavy commands ran one at a time under `tools/cap.sh`/`cap_cargo.sh`;
  no cap fired; each new committed blob is under 8,388,608 B (largest two new
  artifacts 1,797,840 and 1,770,252 B, mode 644). The artifact store total
  (48,758,772 B) is above the tool's display budget because the store is
  additive, as before.
- `research/axis-a/marginal-cost.{json,md}` is refreshed only for the changed
  `current-emission.csv` hash (and receipt if counts change) and is committed
  separately from the source/experiment evidence.
