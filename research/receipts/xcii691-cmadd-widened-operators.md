# XCII.691 — widened fresh-seed held-out cmadd operators (T11.109.2)

- **Date:** 2026-12-16
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Base:** `ce6376a1f3dea3ad92c703b938ae02bf1da473a1` (`staging`)
- **State at write time (`tools/receipt_state.sh`):**

```text
base=ce6376a1f3dea3ad92c703b938ae02bf1da473a1 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

- **Deliverable:** widen the two development-exposed cmadd operators
  (`register_permutation` and `instruction_substitution`) into genuinely fresh
  held-out populations under a release engine rebuilt and frozen at current
  HEAD `ce6376a`, then emit once per variant and kernel-check sequentially.
- **Result in one line:** the frozen current-HEAD release engine and the two new
  content-addressed artifacts are verified; the 279-row census identity refresh
  changed only `compiler_revision` (233 yes / 46 no and cmadd `316f7887…` /
  249,701 B unchanged); the widened generator produced 16 distinct, sound,
  assembled objects (8 register permutations over a decoded 7-register pool with
  the single ABI save slot rebound to `r12–r15`, and 8 sound substitutions
  covering all 8 distinct sound sites across 4 catalogue forms; 24 fresh
  register assignments and 13 sound substitution candidates from 555 prior
  object digests in 28 prior JSON manifests); 11/16 emitted, kernel-checked
  **2/16** (`register_permutation` **0/8** emitted all `TacticException
  Failure("tryfind")`; `instruction_substitution` **3/8** emitted, **2/8**
  kernel-checked, 1 residual-goals, 5 not-emitted), **0 caps fired**, no
  cherry-picking or reruns.

No commit, push, tag, merge, branch switch, or publish was performed. `TODO.md`,
`research/decisions/**`, historical receipts, historical experiment directories,
`research/axis-a/coverage.csv`, canonical coverage cells, and the locked proof
tree were not edited. Scratch is under the git-ignored `.bench/xcii691/**`.

## 0. Resources, caps and limits

`sh tools/mem_guard.sh --cap 8G` before the sweep (and before the build with
`--cap 6G`):

```text
mem_guard: available_gb=31 full_avg10=0.00 class=custom class_cap_gb=8 recommended_gb=10 chosen_gb=8 verdict=allow reason=ok
mem_guard: available_gb=30 full_avg10=0.00 class=custom class_cap_gb=8 recommended_gb=10 chosen_gb=8 verdict=allow reason=ok
```

`resource_before.txt` (recorded in `.bench/xcii691/resource_before.txt` and
quoted in `sweep-freeze.json`):

```text
mem_guard: available_gb=31 full_avg10=0.00 class=custom class_cap_gb=8 recommended_gb=10 chosen_gb=8 verdict=allow reason=ok
               total        used        free      shared  buff/cache   available
Mem:             125          93          20           0          13          31
Swap:            125         125           0
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.2T  114G  92% /mnt/1tb_kingston
```

Every heavy command ran one at a time with
`TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii691/sessions.jsonl`
(ledger final 67 records, as shown in the footer; no memory cap fired; `capped=0` on every variant).
Build/census/tools used 6G; each kernel proof used **8G** (never raised) with
900 s timeout per variant. Two capped runs returned rc=1 for my own errors and
were corrected and rerun: the first generator run matched the Windows-only
`CFI_PUSH(rdi)` line (fixed to rewrite only the `rbx` save slot), and the first
unit test assumed every role define changes for every permutation (fixed to
check any changed define plus push/pop). Kernel/adjudicator rejection outer
caps return rc=5 by design (`sealed: REFUSED`), never a memory cap. No HOL
proof build was run in the foreground; the sequential sweep ran one HOL process
at a time. The proof tree stayed locked (`"locked": true`) and
`research/axis-a/proof-consultations.jsonl` stayed 0 lines.

## 1. Frozen engine at current HEAD `ce6376a`

Release rebuild (6G cap):

```console
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii691/sessions.jsonl \
    CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
    tools/cap.sh --timeout 3600 6G -- cargo build --release --offline
   Compiling tekmerion v0.5.6 (/mnt/1tb_kingston/Tekmerion)
    Finished `release` profile [optimized + debuginfo] target(s) in 1m 11s
cap.sh: group=3695799 rc=0 sampled_group_peak_rss_kb=2931956 max_process_vmhwm_kb=2250196 elapsed_s=71.262
BUILD_RC=0
```

```console
$ sha256sum target/release/emit target/release/emit_x86 Cargo.lock
95e99942ae17c4d32c04fdaad71220674b731f7236383fe5c7c7c93ff3330c23  target/release/emit
ce956482a7c5d2f76b12eb4bce0908f69e718d3dcc2621bd1ed84a4b299b6f2b  target/release/emit_x86
1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1  Cargo.lock
$ stat -c '%s %n' target/release/emit target/release/emit_x86 Cargo.lock
6110904 target/release/emit
6223864 target/release/emit_x86
2392 Cargo.lock
```

Deterministic refreeze twice and update:

```console
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/freeze_sealed_engine.py --out .bench/xcii691/frozen_run1.json
freeze_sealed_engine: wrote .bench/xcii691/frozen_run1.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=3698859 rc=0 sampled_group_peak_rss_kb=28876 max_process_vmhwm_kb=29496 elapsed_s=0.063
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/freeze_sealed_engine.py --out .bench/xcii691/frozen_run2.json
freeze_sealed_engine: wrote .bench/xcii691/frozen_run2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
cap.sh: group=3698907 rc=0 sampled_group_peak_rss_kb=29504 max_process_vmhwm_kb=29544 elapsed_s=0.061
$ cmp .bench/xcii691/frozen_run1.json .bench/xcii691/frozen_run2.json && echo byte_identical=yes
byte_identical=yes
$ sha256sum .bench/xcii691/frozen_run1.json .bench/xcii691/frozen_run2.json research/sealed/frozen.json
2d85ce5e4afdabfe08062eaab84b2115b2891da899d29b8481d86866aaec9472  .bench/xcii691/frozen_run1.json
2d85ce5e4afdabfe08062eaab84b2115b2891da899d29b8481d86866aaec9472  .bench/xcii691/frozen_run2.json
26a5b749762c42df188aec4ed06a44d75e64dea436010f707a670d6977359ac1  research/sealed/frozen.json
$ cp .bench/xcii691/frozen_run1.json research/sealed/frozen.json
$ sha256sum research/sealed/frozen.json
2d85ce5e4afdabfe08062eaab84b2115b2891da899d29b8481d86866aaec9472  research/sealed/frozen.json
```

Content-addressed artifact store and verify (blobs < 8 MiB, mode 644):

```console
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/frozen_artifact.py store --manifest research/sealed/frozen.json
store: emit digest=95e99942ae17c4d32c04fdaad71220674b731f7236383fe5c7c7c93ff3330c23 uncompressed=6110904 stored=1761584 path=research/sealed/artifacts/sha256/95e99942ae17c4d32c04fdaad71220674b731f7236383fe5c7c7c93ff3330c23.xz
store: emit_x86 digest=ce956482a7c5d2f76b12eb4bce0908f69e718d3dcc2621bd1ed84a4b299b6f2b uncompressed=6223864 stored=1779876 path=research/sealed/artifacts/sha256/ce956482a7c5d2f76b12eb4bce0908f69e718d3dcc2621bd1ed84a4b299b6f2b.xz
store=ok stored=2 total_store_bytes=38087656 budget_bytes=20971520
$ chmod 644 research/sealed/artifacts/sha256/*.xz
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json
verify: emit ok digest=95e99942ae17c4d32c04fdaad71220674b731f7236383fe5c7c7c93ff3330c23 bytes=6110904 stored=1761584 path=research/sealed/artifacts/sha256/95e99942ae17c4d32c04fdaad71220674b731f7236383fe5c7c7c93ff3330c23.xz
verify: emit_x86 ok digest=ce956482a7c5d2f76b12eb4bce0908f69e718d3dcc2621bd1ed84a4b299b6f2b bytes=6223864 stored=1779876 path=research/sealed/artifacts/sha256/ce956482a7c5d2f76b12eb4bce0908f69e718d3dcc2621bd1ed84a4b299b6f2b.xz
verify=ok artifacts=2 store=research/sealed/artifacts
$ stat -c '%s %a %n' research/sealed/artifacts/sha256/95e99942ae17c4d32c04fdaad71220674b731f7236383fe5c7c7c93ff3330c23.xz research/sealed/artifacts/sha256/ce956482a7c5d2f76b12eb4bce0908f69e718d3dcc2621bd1ed84a4b299b6f2b.xz
1761584 644 research/sealed/artifacts/sha256/95e99942ae17c4d32c04fdaad71220674b731f7236383fe5c7c7c93ff3330c23.xz
1779876 644 research/sealed/artifacts/sha256/ce956482a7c5d2f76b12eb4bce0908f69e718d3dcc2621bd1ed84a4b299b6f2b.xz
```

Baseline cmadd answer under the new frozen release emitter:

```console
$ target/release/emit_x86 --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
    --query .bench/xcii522/cmadd.statement.txt \
    --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --mode answer --out .bench/xcii691/baseline_original.answer
wrote .bench/xcii691/baseline_original.answer mode=answer task=x86.bignum_cmadd.BIGNUM_CMADD_CORRECT entry=0 last=41 neg=false accumulate=[] bytes=249701
$ sha256sum .bench/xcii691/baseline_original.answer
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/xcii691/baseline_original.answer
$ stat -c '%s %n' .bench/xcii691/baseline_original.answer
249701 .bench/xcii691/baseline_original.answer
```

`research/experiments/xcii691/sweep-freeze.json` records base `ce6376a`, these
release binary digests, `Cargo.lock` `1df1d98a…`, `frozen.json` `2d85ce5e…`,
both artifact blobs, the baseline answer `316f7887…`/249,701 B, and the
resource/cap record.

## 2. Census and derived identity refresh

Debug emitters rebuilt from HEAD (cap line from ledger run 6), then the
279-row census with the XCII.685 spent manifests:

```console
$ TEKMERION_CAP_LEDGER=... CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
    tools/cap.sh --timeout 1800 6G -- cargo build --offline --bin emit --bin emit_x86
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.00s
cap.sh: group=3699171 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.023
$ sha256sum target/debug/emit target/debug/emit_x86
2809c192d3fd07109baa1b0e7c444c328a81ce5773929b6b9f90ee16c15c937a  target/debug/emit
df4ee4f00744d25d6a8a2589013629bad05c25d8706255bc9034cdf3c257e178  target/debug/emit_x86
$ TEKMERION_CAP_LEDGER=... tools/cap.sh --timeout 3600 6G -- \
    python3 tools/emission_census.py --tasks-file .bench/xcii685/tasks.txt \
      --spent-manifest .bench/xcii558/spent-arm-demont.json \
      --spent-manifest research/axis-a/disclosed-development-allowlist.json \
      --out research/axis-a/current-emission.csv
wrote research/axis-a/current-emission.csv rows=279
compiler_revision ce6376a1f3dea3ad92c703b938ae02bf1da473a1
emitter_source_sha256 d90187ba71982a8ebb2eab7304cad7fea8357b2dc6ccd9046a6e3aed84639dfa
```

Before/after comparison (`.bench/xcii691/emission-before.csv` vs refreshed):

```text
before_rows 279
after_rows 279
task_order_identical True
task changed=0
emission_path changed=0
emitted_sha256 changed=0
audit_sha256 changed=0
matches changed=0
command changed=0
compiler_revision changed=279
emitter_sha256 changed=0
emitter_bytes_sha256 changed=0
emitter_source_sha256 changed=0
before_matches {'yes': 233, 'no': 46}
after_matches {'yes': 233, 'no': 46}
cmadd 316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 yes
```

Canonical refreshes/checks (final re-run after the sweep, all capped 6G, rc=0):

```console
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 279
  changed 0
  emitter_source_sha256 d90187ba71982a8ebb2eab7304cad7fea8357b2dc6ccd9046a6e3aed84639dfa
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 279
dimensions_checked 2511
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/current_evidence.py --check
BASE_ROWS 279
EVENTS_APPLIED 165
REJECTIONS 0
ACCEPTED_TASKS 279
RESOLVED_IDENTITIES 279
MISSING 0
$ ... tools/cap.sh --timeout 600 6G -- sh tools/provenance_profiles.sh --check
OK: inference_profiles is fresh (29 measured, 249 unmeasured, 278 accepted)
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (23186 bytes), research/dashboard.json (39884 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
$ ... tools/cap.sh --timeout 600 6G -- python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
```

`evidence-dimensions.csv` stayed unchanged (`changed 0`). No src file changed,
so no construction-record source hash needed refreshing.

## 3. Widened generator

New files under `research/experiments/xcii691/`:
`generate_cmadd_variants.py` (derived from XCII.666, left untouched),
`run_sweep.py`, `test_generator.py`, `generator-manifest.json`,
`variant-manifest.json`, `sweep-freeze.json`.

**Fresh seeds** (documented in the manifest; distinct from all prior seeds
`{464, 4641, 4661, 5331–5336, 6551–6553, 6641–6643, 6661–6663, 6691, 6692, 6721}`):
`register_permutation = 6911`, `instruction_substitution = 6912`.

**Widened register pool decoded from the object/ABI:** x86-64 GPRs minus the
fixed ABI/statement bindings (`rdi,rsi,r9,rcx,r8`), mul/return scratch
(`rax,rdx`), stack/frame (`rsp,rbp` emitter-reserved, `rip`) =
`{rbx,r10,r11,r12,r13,r14,r15}`. The object has one callee-saved save slot
(`push rbx`/`pop rbx`); an ABI-safe assignment uses the two allocatable
caller-saved regs `{r10,r11}` plus exactly one callee-saved register from
`{rbx,r12,r13,r14,r15}`, rebinding the entry `CFI_PUSH`/`CFI_POP` and the
32-bit aliases (`r12d`…`r15d`, `ebx`). 30 safe assignments; 6 excluded
(original + prior exhaustive five over `{r10,r11,rbx}`); **24 fresh
assignments**, seed-shuffled; target 8 selected and emitted.

**Widened substitution catalogue:** all 4 forms implemented with a conservative
CFG register/flag liveness check over the XCII.464 parser/effect model
(including exact trailing-pop layout decoding because widened save slots are
two bytes). Catalogue counts from `generator-manifest.json`:

```text
forms:
  lea_add_arithmetic: candidates=8 sound=3 refused=5  (live-flags:CF=1, live-flags:ZF=4)
  sub_neg_add:        candidates=2 sound=1 refused=1  (clobbered-register-live:rcx=1)
  test_and:           candidates=4 sound=4 refused=0
  zeroing_idiom:      candidates=6 sound=5 refused=1  (live-flags:CF=1)
sound_candidates=13, refused_candidates=7, sound_distinct_sites=8
```

Sound sites selected one per site (8 primaries, seeded order; remaining sound
alternatives are fallbacks): `inc->lea` at tail/body/tloop, `mov r11d,0 ->
mov r11,0`, `test rcx,rcx -> and`, `xor r11,r11 -> and r11,0`,
`sub rdx,rbx -> neg rbx; add rdx,rbx`, `test rdi,rdi -> and`. Refused examples
include `add rax,r11 -> lea` (`live-flags:CF`, CF feeds the loop `adc`),
`dec rdi -> lea` (`live-flags:ZF`), `mov r11d,0 -> xor` (`live-flags:CF`), and
`sub rdi,rcx -> neg rcx; add rdi,rcx` (`clobbered-register-live:rcx`).

**Dedupe:** loaded every JSON manifest with object digests under
`research/experiments/xcii*/` excluding `xcii691`: 40 files scanned, 28 with
object digests, union **555** prior object digests; 16 selected objects all
distinct, none overlapping the original or prior union. Registers: 8/24
candidates consumed; substitutions: 8/13 consumed (one per sound site).
Dedupe also checks the known prior CTA digest (the prior XCII.655
`xor r11,r11 -> mov r11,0` object `49998f56…` is in the loaded union; the
generator test reproduces `9b60132d…` from the prior assignment and confirms it
is in the loaded union).

Generator output (verbatim):

```text
register_permutation: pool=['rbx', 'r10', 'r11', 'r12', 'r13', 'r14', 'r15'] caller=['r10', 'r11'] callee=['rbx', 'r12', 'r13', 'r14', 'r15'] safe_total=30 fresh=24
instruction_substitution: forms=['lea_add_arithmetic', 'sub_neg_add', 'test_and', 'zeroing_idiom'] sound_candidates=13 refused_candidates=7 specs=13
[register_permutation] variant 000 (cand 000): ret=0x81 span=0x82 exit=0x7f object=79d1d4e47d38 emitted
[register_permutation] variant 001 (cand 001): ret=0x81 span=0x82 exit=0x7f object=5a9467549f1d emitted
[register_permutation] variant 002 (cand 002): ret=0x81 span=0x82 exit=0x7f object=233f450cf9d4 emitted
[register_permutation] variant 003 (cand 003): ret=0x81 span=0x82 exit=0x7f object=34084d39b392 emitted
[register_permutation] variant 004 (cand 004): ret=0x81 span=0x82 exit=0x7f object=0330ec688bc5 emitted
[register_permutation] variant 005 (cand 005): ret=0x81 span=0x82 exit=0x7f object=48b05541ad7c emitted
[register_permutation] variant 006 (cand 006): ret=0x81 span=0x82 exit=0x7f object=0404a7adfb2d emitted
[register_permutation] variant 007 (cand 007): ret=0x81 span=0x82 exit=0x7f object=b761bbe13f22 emitted
[instruction_substitution] variant 000 (cand 000): ret=0x80 span=0x81 exit=0x7f object=cedbeed26dbc emitted
[instruction_substitution] variant 001 (cand 001): ret=0x80 span=0x81 exit=0x7f object=ed7b74888e12 emitted
[instruction_substitution] variant 002 (cand 002): ret=0x7f span=0x80 exit=0x7e object=580c999232f4 refused-at-close
[instruction_substitution] variant 003 (cand 003): ret=0x80 span=0x81 exit=0x7f object=0749312715eb refused-at-close
[instruction_substitution] variant 004 (cand 004): ret=0x80 span=0x81 exit=0x7f object=fa2b4cf16487 refused-at-close
[instruction_substitution] variant 005 (cand 005): ret=0x80 span=0x81 exit=0x7f object=d5b01e64524e refused-at-close
[instruction_substitution] variant 006 (cand 006): ret=0x82 span=0x83 exit=0x81 object=4c4092f10258 refused-at-close
[instruction_substitution] variant 007 (cand 007): ret=0x7f span=0x80 exit=0x7e object=c3b8343784e0 emitted

register_permutation       attempts=8 generated=24 consumed=8 selected=8 emitted=8 refused=0 duplicates=0 skipped=0 classes={}
instruction_substitution   attempts=8 generated=13 consumed=8 selected=8 emitted=3 refused=5 duplicates=0 skipped=0 classes={'refused-at-close': 5}
total_variants=16 distinct=16
manifest=research/experiments/xcii691/generator-manifest.json
cap.sh: group=3707472 rc=0 sampled_group_peak_rss_kb=217928 max_process_vmhwm_kb=185424 elapsed_s=3.717
```

Deterministic generator tests (`python3 research/experiments/xcii691/test_generator.py`):

```text
test_all_prior_manifests_are_loaded_for_dedupe ... ok
test_assembled_register_variant_has_exact_two_byte_epilogue_layout ... ok
test_baseline_answer_contract_unchanged ... ok
test_exact_layout_decodes_original_and_epilogue ... ok
test_fresh_seeds_and_prior_seed_disjointness ... ok
test_frozen_layout_and_query_determinism ... ok
test_prior_manifest_version_reproduces_prior_digest_and_is_deduped ... ok
test_refusal_classification ... ok
test_register_pool_is_widened_and_decoded_from_object ... ok
test_register_rewrite_rebinds_define_alias_and_save_slot ... ok
test_register_rewrite_refusals ... ok
test_soundness_refuses_live_flag_and_live_clobber_rewrites ... ok
test_substitution_catalogue_contains_all_required_forms ... ok
test_substitution_specs_cover_eight_distinct_sound_sites ... ok
test_targets_and_dedupe_scope ... ok

----------------------------------------------------------------------
Ran 15 tests in 0.218s

OK
cap.sh: group=3708546 rc=0 sampled_group_peak_rss_kb=23772 max_process_vmhwm_kb=25400 elapsed_s=0.261
TEST_RC=0
```

## 4. Sequential sealed kernel sweep

Pre-run freeze written to `sweep-freeze.json` before any kernel check. Sweep
command (one variant at a time; each emitted answer through
`tools/cap.sh --timeout 900 8G -- tools/sealed_capture.sh --task
x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --arch x86 --statement <abs query>
--library-dir .bench/xcii34/gen --object <abs object> --answer <abs answer>
--exec-ctor X86_MK_CORE_EXEC_RULE --cap 8G --timeout 900 --workdir <abs>`):

```console
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii691/sessions.jsonl \
    python3 research/experiments/xcii691/run_sweep.py
sweep: ledger=.bench/xcii691/sessions.jsonl records_before=18
sweep: freeze ok emit_x86=ce956482a7c5d2f76b12eb4bce0908f69e718d3dcc2621bd1ed84a4b299b6f2b Cargo.lock=1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1 rev=ce6376a1f3de
[  1/16] register_permutation     000 tactic-failed hyp=None frees=None mask=None bound=False adm=TacticException 69.0s
[  2/16] register_permutation     001 tactic-failed hyp=None frees=None mask=None bound=False adm=TacticException 69.3s
[  3/16] register_permutation     002 tactic-failed hyp=None frees=None mask=None bound=False adm=TacticException 69.7s
[  4/16] register_permutation     003 tactic-failed hyp=None frees=None mask=None bound=False adm=TacticException 70.2s
[  5/16] register_permutation     004 tactic-failed hyp=None frees=None mask=None bound=False adm=TacticException 69.0s
[  6/16] register_permutation     005 tactic-failed hyp=None frees=None mask=None bound=False adm=TacticException 69.2s
[  7/16] register_permutation     006 tactic-failed hyp=None frees=None mask=None bound=False adm=TacticException 69.0s
[  8/16] register_permutation     007 tactic-failed hyp=None frees=None mask=None bound=False adm=TacticException 69.4s
[  9/16] instruction_substitution 000 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ConclusionMismatch 123.8s
[ 10/16] instruction_substitution 001 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ConclusionMismatch 123.2s
[ 11/16] instruction_substitution 002 not-emitted  hyp=None frees=None mask=None bound=False adm=None 0.0s
[ 12/16] instruction_substitution 003 not-emitted  hyp=None frees=None mask=None bound=False adm=None 0.0s
[ 13/16] instruction_substitution 004 not-emitted  hyp=None frees=None mask=None bound=False adm=None 0.0s
[ 14/16] instruction_substitution 005 not-emitted  hyp=None frees=None mask=None bound=False adm=None 0.0s
[ 15/16] instruction_substitution 006 not-emitted  hyp=None frees=None mask=None bound=False adm=None 0.0s
[ 16/16] instruction_substitution 007 residual-goals hyp=None frees=None mask=None bound=False adm=MissingVerdict 121.3s
sweep: freeze unchanged after run
counts: {"instruction_substitution": {"capped": 0, "compile_or_link_failed": 0, "emitted": 3, "kernel_checked": 2, "kernel_not_checked": 1, "no_verdict": 0, "not_emitted": 5, "not_run": 0, "residual_goals": 1, "tactic_failed": 0, "total": 8}, "register_permutation": {"capped": 0, "compile_or_link_failed": 0, "emitted": 8, "kernel_checked": 0, "kernel_not_checked": 8, "no_verdict": 0, "not_emitted": 0, "not_run": 0, "residual_goals": 0, "tactic_failed": 8, "total": 8}}
overall: {"capped": 0, "compile_or_link_failed": 0, "emitted": 11, "kernel_checked": 2, "kernel_not_checked": 9, "no_verdict": 0, "not_emitted": 5, "not_run": 0, "residual_goals": 1, "tactic_failed": 8, "total": 16}
pass_rates: {"instruction_substitution": {"emitted_over_total": "3/8", "emitted_percent": 37.5, "kernel_checked_over_emitted": "2/3", "kernel_checked_over_emitted_percent": 66.67, "kernel_checked_over_total": "2/8", "kernel_checked_over_total_percent": 25.0}, "overall": {"emitted_over_total": "11/16", "emitted_percent": 68.75, "kernel_checked_over_emitted": "2/11", "kernel_checked_over_emitted_percent": 18.18, "kernel_checked_over_total": "2/16", "kernel_checked_over_total_percent": 12.5}, "register_permutation": {"emitted_over_total": "8/8", "emitted_percent": 100.0, "kernel_checked_over_emitted": "0/8", "kernel_checked_over_emitted_percent": 0.0, "kernel_checked_over_total": "0/8", "kernel_checked_over_total_percent": 0.0}}
admission_class_counts: {"ConclusionMismatch": 2, "MissingVerdict": 1, "TacticException": 8}
stop: completed all 16 variants
```

Per-variant exact check (from `variant-manifest.json`; layout numerals, object
and answer sha, kernel status/binding/admission class are recorded there):

```text
register_permutation 000 obj=79d1d4e47d381620c56fe15f36e1e0cdd87e7a8c1817eb96cbe6f1ce080a3aca ans=990e8aa7b11f69919a696b781bcd2e479d99770765be45a479ee11a47f416a64 span=0x82 exit=0x7f emitted=true kstatus=tactic-failed objbound=false adm=TacticException
register_permutation 001 obj=5a9467549f1d60b5442b81b5a6c3a6a1dc9d55ab0ebeeaa7cf8b629ee9f94ffc ans=30c4d86fc9543306904b7fa6ebb73365363b2781f6d4678bac00ea46de095dbb span=0x82 exit=0x7f emitted=true kstatus=tactic-failed objbound=false adm=TacticException
register_permutation 002 obj=233f450cf9d40603678875473943ecb8b563bcc7a51e4ef5c6998f490e4f16ac ans=1b07255b1a6b487f0c5da6c2fb0b91056aff9a38c90ae9a9a706668f7f1d93ca span=0x82 exit=0x7f emitted=true kstatus=tactic-failed objbound=false adm=TacticException
register_permutation 003 obj=34084d39b392433779380c0c02dedf29cb8d0fbccf0a2c7838630b45d03fcf84 ans=9ac3a094f665985e92f2ce7aaedf43e372dbf2ae5a9fdfd0a3b67e3968ac9efd span=0x82 exit=0x7f emitted=true kstatus=tactic-failed objbound=false adm=TacticException
register_permutation 004 obj=0330ec688bc5f7522b7c436e52f749a0a9fd3e8f70c6d2d1d1b2b35eab7aa59a ans=d94cfe25a41587e37436950c59285e616df09e05b2171f8e2e4fa98043b4f008 span=0x82 exit=0x7f emitted=true kstatus=tactic-failed objbound=false adm=TacticException
register_permutation 005 obj=48b05541ad7ca838cd2e256c335124d92590155b9c7d5be79552430fc049b68d ans=4d55c7de729e51cb0cf19a51a199891cc56cd3fe1f2782bdd90f0127d767d2ba span=0x82 exit=0x7f emitted=true kstatus=tactic-failed objbound=false adm=TacticException
register_permutation 006 obj=0404a7adfb2d70badeb858995b062c9e580c6d832c360e106b07b3688c98f4c3 ans=d1d4751319a40dc22b1aa506987694bda334c00800f6820c2eeab364cf1353d4 span=0x82 exit=0x7f emitted=true kstatus=tactic-failed objbound=false adm=TacticException
register_permutation 007 obj=b761bbe13f22f9ce58b5ab634dadaa772621eed37d8629bb673873500a0ab22d ans=0d1619628f0387359c30bfc7c28d37069d726f9191a3e38e2ce3e36c30d87ec4 span=0x82 exit=0x7f emitted=true kstatus=tactic-failed objbound=false adm=TacticException
instruction_substitution 000 obj=cedbeed26dbc469273f4a482f2a5a7507ee1c981dbbbb715054b4ebce8b24a9a ans=abe501bd73a12c2613fc48801715f1551cc8ea5e3038836846c1298f79a80891 span=0x81 exit=0x7f emitted=true kstatus=checked verdict="===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=8ac10869f4124565e8e0e13cd710fddc2a656654dd42b7b70d26b421756963a4 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=cedbeed26dbc469273f4a482f2a5a7507ee1c981dbbbb715054b4ebce8b24a9a" objbound=true adm=ConclusionMismatch
instruction_substitution 001 obj=ed7b74888e120d1a504ff80edadecc7b8dba10c2b96157770f9e04998acbbfe8 ans=abe501bd73a12c2613fc48801715f1551cc8ea5e3038836846c1298f79a80891 span=0x81 exit=0x7f emitted=true kstatus=checked verdict="===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=8ac10869f4124565e8e0e13cd710fddc2a656654dd42b7b70d26b421756963a4 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=ed7b74888e120d1a504ff80edadecc7b8dba10c2b96157770f9e04998acbbfe8" objbound=true adm=ConclusionMismatch
instruction_substitution 002 obj=580c999232f419dc4de780daf0eade80c3bbe6cdf6c30e61da596f5eddaceae8 ans=None span=0x80 exit=0x7e emitted=false kstatus=not-emitted objbound=false adm=None
instruction_substitution 003 obj=0749312715ebf70ae107672486369ac3c18a7f8f01888800a16e6d1bd0e700f9 ans=None span=0x81 exit=0x7f emitted=false kstatus=not-emitted objbound=false adm=None
instruction_substitution 004 obj=fa2b4cf16487e6b84f79b87e6efaa18d5b88ea55514d35e9486d99a9b2acf4e3 ans=None span=0x81 exit=0x7f emitted=false kstatus=not-emitted objbound=false adm=None
instruction_substitution 005 obj=d5b01e64524e0c14e71c14f32dd3de7fbc3a88e293f2c19875a3e8775abf74c1 ans=None span=0x81 exit=0x7f emitted=false kstatus=not-emitted objbound=false adm=None
instruction_substitution 006 obj=4c4092f10258197a7b8488a40a60f41380101fbb740052c7c9381ba55cfdb632 ans=None span=0x83 exit=0x81 emitted=false kstatus=not-emitted objbound=false adm=None
instruction_substitution 007 obj=c3b8343784e0b538673dd0b8796504fd7c31599a2ff2f42e7bf923e65863b511 ans=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 span=0x80 exit=0x7e emitted=true kstatus=residual-goals objbound=false adm=MissingVerdict
```

Exact named failures (verbatim log lines):

```text
# all 8 register variants: kernel_reg_000..007.log
Failed after (user) CPU time of 6.89999999963e-05: Failure("tryfind")
ANSWER_EXCEPTION: Failure("tryfind")
===TACTIC EXCEPTION===
Failure("tryfind")
Rejection: TacticException { detail: Diagnostic { text: "the capture recorded a tactic exception" } }

# instruction_substitution 007 (test rdi,rdi -> and rdi,rdi): kernel_subst_007.log
CMADD_M1_R1_FAIL: Failure("mk_comb: types do not agree") TRACE: Raised at Stdlib.failwith in file "stdlib.ml", line 29, characters 17-33
CMADD_M1_R2_FAIL: Failure("ACCEPT_TAC") TRACE: Raised at Stdlib.failwith in file "stdlib.ml", line 29, characters 17-33
CMADD_R1_FAIL: Failure("mk_comb: types do not agree")
CMADD_R2_FAIL: Failure("ACCEPT_TAC")
===RESIDUAL===
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
```

The 8 register emitted answers all contain the route template's fixed
`let CMADD_REGS = [`RAX`; `RBX`; `RCX`; `RDX`; `RDI`; `RSI`; `R8`; `R9`;
`R10`; `R11`; `CF`; `ZF`]` and the frozen statement's `MAYCHANGE` list omits
`r12–r15`; the selected variants use those registers for the free roles. Thus
the widened pool exposes a current route/tactic frame limitation, reported here
as a failed kernel check, not suppressed or rerun. The substitution residual
`test -> and` is semantically sound under the conservative checker but the
route tactic also fails on that instruction-shape difference (4 residual
subgoals). The two `checked` substitution variants are the tail `inc -> lea`
(`cedbeed2…`) and tail `mov r11d,0 -> mov r11,0` (`ed7b7488…`), both bound to
their own variant objects with `hyp=0 frees=0 axiom_mask=1,2,3`; their
`ConclusionMismatch` admission class is the expected identity refusal because
the adjudicator expects the original task statement/object, not a proof
failure.

## 5. Rates, distinct answers and normalisation grouping

Exact counts/rates from `variant-manifest.json`:

| operator | emitted/total | kernel checked/emitted | kernel checked/total | tactic-failed | residual-goals | not-emitted | capped |
|---|---:|---:|---:|---:|---:|---:|---:|
| `register_permutation` | 8/8 (100%) | 0/8 (0%) | 0/8 (0%) | 8 | 0 | 0 | 0 |
| `instruction_substitution` | 3/8 (37.5%) | 2/3 (66.67%) | 2/8 (25%) | 0 | 1 | 5 | 0 |
| overall | 11/16 (68.75%) | 2/11 (18.18%) | 2/16 (12.5%) | 8 | 1 | 5 | 0 |

Distinct answer hashes and group sizes (emitted answers, `normalisation_groups` in the manifest):

- `register_permutation`: **8 distinct answer hashes**, each group size 1
  (`990e8aa7…`, `30c4d86f…`, `1b07255b…`, `9ac3a094…`, `d94cfe25…`,
  `4d55c7de…`, `d1d47513…`, `0d161962…`).
- `instruction_substitution`: **2 distinct answer hashes**: `316f7887…`
  group size 1 (index 7, `test -> and` same-layout), and `abe501bd…` group
  size 2 (indices 0 and 1: tail `inc -> lea` and `mov r11d,0 -> mov r11,0`,
  both one-byte layout extensions sharing the emitted answer shape). The 5
  not-emitted variants have no answer.

## 6. Changed files and honesty/limits

Tracked modifications (all tool-produced): `research/sealed/frozen.json`,
`research/axis-a/current-emission.csv`, `research/CLAIMS.md`,
`research/DASHBOARD.md`, `research/dashboard.json`. New files: two
content-addressed blobs under `research/sealed/artifacts/sha256/`
(`95e99942….xz` 1,761,584 B mode 644; `ce956482….xz` 1,779,876 B mode 644),
the new experiment files under
`research/experiments/xcii691/`, and this receipt. `evidence-dimensions.csv`,
`coverage.csv`, canonical coverage/ledger cells, `TODO.md`, decisions,
historical receipts/experiment dirs, and the locked proof tree were not edited.
No src file changed. No commit, push, tag, merge, branch switch or publish was
performed.

**Honesty and limits:**

- All 16 variants were attempted once; nothing was rerun or cherry-picked.
  Kernel outcomes are negative overall: `register_permutation` 0/8
  kernel-checked (all 8 `TacticException Failure("tryfind")`), and
  `instruction_substitution` 2/8 kernel-checked, 1 residual-goals, 5
  not-emitted (emitter `refused-at-close`). No cap fired on any variant
  (`capped=0`); no variant timed out (elapsed ≤ 123.8 s, cap log lines rc=0).
- The widened register pool uses `r12–r15` via rebinding the single entry
  save/restore slot and aliases. The kernel failures are reported as a real
  current-engine route/tactic limitation (the emitted proof template keeps the
  fixed original `CMADD_REGS`/`MAYCHANGE` frame), not covered up.
- The substitution catalogue is conservative on this routine: 13 sound
  candidates over 8 sound sites, 7 refusals with typed reasons (live flags or
  live clobbered registers). Not every sound candidate emits: the route
  classifier/close accepts only some forms; those five selected variants are
  honestly recorded as `not-emitted` and contribute to the emitted denominator.
- **Development-exposed after this receipt:** seeds `6911` and `6912`, the 24
  fresh register assignments, the 13 sound substitution candidates, the 16
  selected objects, and all emitted answers were development-exposed by this
  run. They are no longer blind or held-out; no blind or independent-synthesis
  claim is made. This is a same-algorithm mutation/generality probe with a
  specification-layout adaptation, not coverage of all possible schedules and
  not an official benchmark pass@1 result.
- No coverage row, proof row, synthesis claim, or safety certification is
  added. The proof tree remains locked and the exposure log remains 0 lines.
- `tools/marginal_cost.py` may drift after adding this receipt footer; the
  orchestrator handles post-commit refresh as noted in the brief.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=67 elapsed_s=2173.489 max_session_s=243.985 nonzero_rc=13
<!-- END TEKMERION_HARNESS_SESSIONS -->
