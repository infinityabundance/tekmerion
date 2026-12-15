# XCII.661 / T11.107.1 — register-role-parametric `x86.bignum_cmadd` emitter route

- **Date:** 2026-12-15
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging` at `a3cb03e` (working tree clean at dispatch; no commit, push, tag, branch switch or new branch was made by this task)
- **Task:** P0 T11.107.1 — make the `x86.bignum_cmadd` emitter route register-role-parametric; decode `i`/`h`/`r` from the decoded plan/steps, substitute them fail-closed into the committed tactic template, preserve the original answer byte-for-byte, and re-run the five XCII.655 register-permutation variants through the sealed kernel.

## 0. Result in one line

The three free local roles are now decoded structurally (`i` index, `h` accumulator/carry, `r` borrow temporary) and substituted into `tools/cmadd_tactic_template.ml`; the original answer is unchanged (`sha256 316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4`, 249,701 bytes), the five XCII.655 register variants emit with their own register names, and the sealed kernel pass rate moves from **0/5** (XCII.655) to **1/5** checked: variant 000 closes (`===VERDICT=== status=checked … hyp=0 frees=0 axiom_mask=1,2,3`, bound to the variant object). Variants 001–004 reach a named layout residual, not a register-role failure: the committed `CMADD_NO_BOUND` lemma requires `nonoverlapping_modulo (2 EXP 64) (pc,128)` while those shorter objects' generated queries assume `(pc,0x7f)` (127-byte text).

## 1. Resource record

At dispatch:

```text
$ free -g
              total        used        free      shared  buff/cache   available
Mem:            125          31          87           0           8          94
Swap:           125          78          46
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme0n1p1  1.3T  1.1T  155G  88% /mnt/1tb_kingston
```

Before the full test run:

```text
$ free -g | head -2
              total        used        free      shared  buff/cache   available
Mem:            125          27          55           0          43          98
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme0n1p1  1.3T  1.1T  154G  88% /mnt/1tb_kingston
```

- Every cargo test, clippy, build, emitter/compiler/link and kernel command used `tools/cap.sh` (12G cap, one HOL process at a time).
- No cap fired. The largest sampled group RSS was the `tools_arith_derive` test build (`sampled_group_peak_rss_kb=5041800`, < 12G); kernel group peak RSS was ≤ 472,576 kB in the compile step and ≤ 362,024 kB in the HOL kernel step.
- Free disk stayed ≥ 154 GB (> 3 GB floor). All scratch logs/answers/workdirs live under git-ignored `.bench/xcii661/**`.
- Tracked blobs touched are well below 8 MiB (largest edited tracked file is `tools/cmadd_tactic_template.ml`, 242,415 bytes; this receipt is far smaller).

## 2. Decoded register-role table (structural, no task id or object path)

The decoder is `arith_derive::cmadd_register_roles(arch, plan, steps)` in `src/tools/arith_derive/cmadd.rs` (lines 240–466). It takes only the decoded `shape::LoopPlan` and `derive::Step` stream from `disasm::disassemble` + `shape::analyze_loop`.

| object | decoded `(i, h, r)` (HOL spelling) | XCII.655 generator `role_map` (lowercase) | match |
|---|---|---|---|
| `.bench/s2n-bignum/x86/generic/bignum_cmadd.o` (original) | `R10`, `R11`, `RBX` | `i=r10, h=r11, r=rbx` (generator `free_roles.original_registers`) | yes |
| `..._register_permutation_000.o` | `R11`, `R10`, `RBX` | `i=r11, h=r10, r=rbx` | yes |
| `..._register_permutation_001.o` | `RBX`, `R10`, `R11` | `i=rbx, h=r10, r=r11` | yes |
| `..._register_permutation_002.o` | `RBX`, `R11`, `R10` | `i=rbx, h=r11, r=r10` | yes |
| `..._register_permutation_003.o` | `R10`, `RBX`, `R11` | `i=r10, h=rbx, r=r11` | yes |
| `..._register_permutation_004.o` | `R11`, `RBX`, `R10` | `i=r11, h=rbx, r=r10` | yes |

How each role is derived structurally:

- **`i` (index):** `plan.principal` phase's `secondary_counter` must be `(i, Up)` and must differ from the principal loop counter; the tail phase must advance the same register (as its counter or secondary counter). The principal and tail phase bodies must each update exactly one upward induction register (`inc`) and it must equal `i`; the scaled memory index registers `[base + i*8]` in both phase bodies must be exactly `{i}`. This rejects ambiguous or missing index roles.
- **`h` (accumulator / high carry):** in the principal body there must be exactly one `adc reg, [mem]` destination (`h`), exactly one `mov h, rdx`, exactly one `add rax, h`, and after the principal loop exactly one `mov rax, h`; `h` must also be in the plan's decoded `carry.registers`. This identifies the accumulator even though `plan.carry.register` alone can name the borrow/scratch chain (`RDX`/`R`).
- **`r` (borrow temporary):** in the principal body there must be exactly one self-borrow `sbb r, r` and exactly one `sub rdx, r` consuming that same `r`; `r` must be in the plan's decoded `carry.registers`.
- All three must be distinct, non-empty, canonical HOL uppercase names, and not in `CMADD_FIXED_ABI_REGS = [RAX, RDI, RSI, RCX, RDX, R8, R9, RSP, RBP, RIP]`. `RBX` remains allowed as a free local role because it is one of the XCII.655 free pool registers, not a fixed ABI role of this statement.
- The library `tools/cmadd_library_check.ml` `CMADD_REGS` list already contains `RAX, RBX, RCX, RDX, RDI, RSI, R8, R9, R10, R11, CF, ZF`, so it remains valid for every `{R10, R11, RBX}` permutation; no library register-set change was needed.

## 3. Code and template changes

### 3.1 Template

`tools/cmadd_tactic_template.ml` (3567 lines before and after):

- `R11` → `@@CMADD_H@@` (153 standalone tokens)
- `R10` → `@@CMADD_I@@` (18 standalone tokens)
- `RBX` → `@@CMADD_R@@` (2 standalone tokens)
- No standalone `R11`, `R10`, or `RBX` remains in the template. Label/string/identifier names that merely embed an old name (`R11V`, `R11V2`, `R11VAL`, `R11W`, `R11_3`, `R11_9`, `R10ONE`, `R10W`, `R10_3`, `R10_3RAW`, `R10_R0`…`R10_R2`, `R2_R11`, `S_R11VAL`) were left unchanged, so every `LABEL_TAC`/`USE_THEN` pair remains internally consistent.
- Substituting the original roles back (`H=R11, I=R10, R=RBX`) reproduces the pre-edit template byte-for-byte (`sha256 456252e74ee8c0a6bf2fa86a895612829ab5f8971b8f7150203fe236ee98ac9f`). New template: `sha256 594a82994ec6074f6389c1e6c37eb03c179b519ed2cb94987d422657c794ad82`, 242,415 bytes.

### 3.2 Rust

- `src/tools/arith_derive/cmadd.rs`:
  - added `CmaddRegisterRoles { i, h, r }`, `CMADD_FIXED_ABI_REGS`, and `CmaddRegisterRoles::validate()` (empty / malformed / fixed-ABI / duplicate refusal);
  - added the structural decoder `cmadd_register_roles(arch, plan, steps)`;
  - added `registers: &'a CmaddRegisterRoles` to `CmaddTacticParams`;
  - `cmadd_route_tactic_from_repo` validates the roles, requires each template placeholder (including `@@CMADD_I@@`, `@@CMADD_H@@`, `@@CMADD_R@@`) to exist, substitutes the three register roles alongside statement roles/offsets, and refuses any leftover `@@CMADD_` placeholder.
- `src/tools/arith_derive/mod.rs`: exported `cmadd_register_roles`, `CmaddRegisterRoles`, `CMADD_FIXED_ABI_REGS`.
- `src/tools/emit.rs`: `cmadd_principal_answer_tactic` now calls `arith_derive::cmadd_register_roles(arch, plan, steps)` and passes the decoded roles in `CmaddTacticParams`; no task id, routine name or object path is consulted.
- `tests/tools_arith_derive.rs`: added original + five-variant decode test; synthetic refusal test for missing/duplicate/fixed-ABI roles, template missing placeholder, and mutated-step missing `sbb r,r`; permuted-variant answer-emission test asserting each variant's `i`/`h`/`r` appears in the role-specific template positions and stale original role tokens are absent; added 249,701-byte size assertion beside the existing original sha assertion.

### 3.3 Original answer byte-identity

Debug emitter built from the changed source (no release build needed; `cargo build --offline`, rc=0):

```text
target/debug/emit_x86 sha256 d8b852f5159dffa79b1ba27f398b218d63a420aa763c4c5db647a16ffe18f146
$ target/debug/emit_x86 --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
    --query .bench/xcii522/cmadd.statement.txt \
    --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --mode answer --out .bench/xcii661/ans/original.final.answer
emit_rc=0
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/xcii661/ans/original.final.answer
249701 .bench/xcii661/ans/original.final.answer
```

The route reasons are unchanged (existing cmadd test asserts stored-limb-front, both sequential summaries, `sequential-summed count=2 phases=[0:RCX:N0,1:RDI:N1]`, and `cmadd-principal-answer bytes=218680`; current output shows the same lines, e.g. `ROUTE_REASON reason=cmadd-principal-answer bytes=218680`).

## 4. Tests and checks (verbatim results)

All cargo runs used `tools/cap.sh` with 12G, sequential (one command at a time).

### 4.1 `cargo test --offline --test tools_arith_derive`

```text
$ tools/cap.sh --timeout 1800 12G -- cargo test --offline --test tools_arith_derive
test result: ok. 181 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.27s
cap.sh: group=416862 rc=0 sampled_group_peak_rss_kb=405160 max_process_vmhwm_kb=186328 elapsed_s=1.330
```

New tests present and passing in that run:

```text
test the_cmadd_register_roles_and_expansion_refuse_ambiguous_or_missing_roles ... ok
test the_cmadd_register_roles_decode_from_the_original_and_xcii655_permuted_objects ... ok
test the_live_cmadd_route_sums_both_phases_through_the_verified_stored_limb_front ... ok
test xcii655_cmadd_register_permutations_emit_with_their_decoded_roles ... ok
```

### 4.2 `cargo test --offline --test tools_emit`

```text
$ tools/cap.sh --timeout 1200 12G -- cargo test --offline --test tools_emit
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.40s
cap.sh: group=417179 rc=0 sampled_group_peak_rss_kb=95820 max_process_vmhwm_kb=99312 elapsed_s=0.685
```

### 4.3 `cargo test --offline --lib tools::emit`

```text
$ tools/cap.sh --timeout 2400 12G -- cargo test --offline --lib tools::emit
test result: ok. 249 passed; 0 failed; 0 ignored; 0 measured; 787 filtered out; finished in 0.32s
cap.sh: group=417429 rc=0 sampled_group_peak_rss_kb=4319020 max_process_vmhwm_kb=4685704 elapsed_s=77.684
```

### 4.4 `cargo clippy --offline --all-targets -- -D warnings`

```text
$ tools/cap.sh --timeout 1200 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.5.4 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 6.95s
cap.sh: group=419420 rc=0 sampled_group_peak_rss_kb=3215684 max_process_vmhwm_kb=1588668 elapsed_s=7.008
```

`rustfmt --edition 2021 --check` on the four changed Rust files returned rc=0.

### 4.5 `cargo build --offline`

```text
$ tools/cap.sh --timeout 900 12G -- cargo build --offline
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.04s
cap.sh: group=420770 rc=0 sampled_group_peak_rss_kb=26200 max_process_vmhwm_kb=26592 elapsed_s=0.058
```

### 4.6 Construction-record, hand choices and dashboard checks

See §6 for the construction-record refresh. Verbatim checker/hand-choice results:

```text
$ python3 tools/evidence_dimensions.py --check-construction-record research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json
construction_record x86.bignum_cmadd.BIGNUM_CMADD_CORRECT
  sha256 7f3b7717fbf2d29303b253ec9ae67f65a8b2ccaf0516d46e188494ad870ab532
  method templated
  answer_sha256 316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4
  hand_choices_count 4
  hand_choices_items 4 derived=4 no_longer_needed=0 still_hand_supplied=0
  hand_authored_texts 8 routine_specific=4
admitted 1

$ python3 tools/hand_choices.py
x86 cmadd: 4 routine-specific hand-authored texts + 0 still-hand-supplied historical items (4 derived, 0 no longer needed of 4)
...
TOTAL: 5 hand choice(s) across 2 record(s) (5 routine-specific hand-authored texts + 0 still hand-supplied historical items; 17 derived, 5 no longer needed; historical 15 premises + 7 terminal-stitch facts)
```

`python3 tools/research_dashboard.py --check` returns rc=1 with pre-existing unrelated drift: generated docs record TODO totals 3259/1904 while the committed `TODO.md` has 3261/1906. `git diff` confirmed the only dashboard delta is those two TODO counts; the generated `research/DASHBOARD.md` and `research/dashboard.json` were restored to HEAD and were not hand-edited. `TODO.md`, README/CHANGELOG, coverage/evidence ledger cells, `research/sealed/**`, and historical receipts were not modified.

## 5. Five XCII.655 register-permutation variants: emitter and kernel

### 5.1 Emission (debug emitter sha `d8b852f5…`)

Each variant was emitted with the XCII.655 generated query and staged variant object:

```text
target/debug/emit_x86 --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
  --query .bench/xcii655/query/register_permutation_<idx>.query \
  --object .bench/s2n-bignum/x86/generic/bignum_cmadd_xcii655_register_permutation_<idx>.o \
  --mode answer --out .bench/xcii661/ans/reg_<idx>.answer
```

| idx | decoded `(i,h,r)` | emitter rc | answer sha256 | bytes |
|---|---|---|---|---|
| 000 | `R11,R10,RBX` | 0 | `c2c53d2f4a0e44146f5823e1e3488aebda57a963bb9af080a6443023ad816841` | 249701 |
| 001 | `RBX,R10,R11` | 0 | `ad1cbe3b933ba25894a96cda3f7826d33c42434447c68d6debd4a66dce010d9d` | 249701 |
| 002 | `RBX,R11,R10` | 0 | `0ef3abbc7c933dedde40f254a4abfb44e5f52eac6f9ae75e8f45af1695bc3327` | 249701 |
| 003 | `R10,RBX,R11` | 0 | `61d2c12b490a49a1732905a944f6f9c7cdf8e25de268cd4f304bbd4f78f77e2f` | 249701 |
| 004 | `R11,RBX,R10` | 0 | `29ff88387932d2ca1424e1da998acc85952b87b0b8e177e4c4b41baaa35c6349` | 249701 |

All five emitted answers differ from the original answer hash and carry the variant's role registers; no `@@CMADD_` placeholder remains.

### 5.2 Kernel runs (sequential, one at a time)

Command form used for each variant (one at a time; absolute `--workdir` because `sealed_capture.sh` changes directory before its inner cap call — see note below):

```sh
TEKMERION_CAP_LEDGER=.bench/xcii661/sessions.jsonl \
  tools/cap.sh --timeout 900 12G -- tools/sealed_capture.sh \
    --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --arch x86 \
    --statement .bench/xcii655/query/register_permutation_<idx>.query \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_cmadd_xcii655_register_permutation_<idx>.o \
    --answer .bench/xcii661/ans/reg_<idx>.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 900 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii661/sealed_reg_<idx>
```

Harness note: the first attempt with relative `--workdir .bench/xcii661/sealed_reg_000` failed before any kernel process with `kernel rc=127` / `No such file or directory` because `sealed_capture.sh` cd's into the relative workdir and then executes the relative `$workdir/sealed.exe`; it is recorded in the root ledger as the first session (`elapsed_s=14.290`, rc=5). The same directory was then run with the absolute `--workdir` path. Also, the relative `TEKMERION_CAP_LEDGER` is inherited by inner `cap.sh` calls after the capture script's `cd`, so inner compile/link/kernel cap records land in `$workdir/.bench/xcii661/sessions.jsonl`; the specified root ledger has the outer cap records.

| idx | before (XCII.655) | after status | verdict line / residual | admission class | kernel rc |
|---|---|---|---|---|---|
| 000 | residual-goals, not checked, MissingVerdict | **checked** | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c… hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=9b60132d2d5603c44581dfd9e817113d93cbb6f716179694c4aba493d1d5fe9d`; transcript also prints `===CLOSED===` | `ObjectMismatch { expected: "88cf174a…", found: "9b60132d…" }` — expected identity refusal, not a proof failure | 0 |
| 001 | residual-goals, not checked, MissingVerdict | residual-goals; no explicit verdict | `CMADD_M1_R0_FAIL: Failure("tryfind")` after `MARK R0_M1_S0`; same 9 markers as 002–004. Residual goal carries `nonoverlapping_modulo (2 EXP 64) (pc,127) (z,8 * p)` while the committed `CMADD_NO_BOUND` lemma requires `(pc,128)` | `MissingVerdict` (adjudicator rc=1, kernel rc=0) | 0 |
| 002 | residual-goals, not checked, MissingVerdict | residual-goals; no explicit verdict | same named residual (`CMADD_M1_R0_FAIL: Failure("tryfind")`; 127 vs 128 code-span bound) | `MissingVerdict` | 0 |
| 003 | residual-goals, not checked, MissingVerdict | residual-goals; no explicit verdict | same named residual | `MissingVerdict` | 0 |
| 004 | residual-goals, not checked, MissingVerdict | residual-goals; no explicit verdict | same named residual | `MissingVerdict` | 0 |

Outer cap lines (verbatim):

```text
000: cap.sh: group=391342 rc=5 sampled_group_peak_rss_kb=39460 max_process_vmhwm_kb=6208 elapsed_s=125.465
001: cap.sh: group=398358 rc=5 sampled_group_peak_rss_kb=39460 max_process_vmhwm_kb=6160 elapsed_s=76.597
002: cap.sh: group=402829 rc=5 sampled_group_peak_rss_kb=39388 max_process_vmhwm_kb=6168 elapsed_s=76.452
003: cap.sh: group=407323 rc=5 sampled_group_peak_rss_kb=34992 max_process_vmhwm_kb=8292 elapsed_s=75.855
004: cap.sh: group=411622 rc=5 sampled_group_peak_rss_kb=39276 max_process_vmhwm_kb=6120 elapsed_s=75.627
```

Inner HOL kernel cap lines (verbatim, from each workdir ledger):

```text
000: cap.sh: group=392212 rc=0 sampled_group_peak_rss_kb=362024 max_process_vmhwm_kb=362024 elapsed_s=111.681
001: cap.sh: group=399226 rc=0 sampled_group_peak_rss_kb=334004 max_process_vmhwm_kb=334004 elapsed_s=62.828
002: cap.sh: group=403689 rc=0 sampled_group_peak_rss_kb=333356 max_process_vmhwm_kb=333356 elapsed_s=62.619
003: cap.sh: group=408200 rc=0 sampled_group_peak_rss_kb=333344 max_process_vmhwm_kb=333344 elapsed_s=61.920
004: cap.sh: group=412482 rc=0 sampled_group_peak_rss_kb=333084 max_process_vmhwm_kb=333084 elapsed_s=61.848
```

Admission note: the XCII.655 generated queries keep the original task's independently prepared expected statement/object digests in the adjudicator, so a variant's own checked proof is necessarily refused at admission as `ObjectMismatch` (variant 000) or `MissingVerdict` (when the tactic leaves residuals). As in XCII.655 this is an identity refusal, not a proof failure; the verdict line for 000 binds the variant object sha `9b60132d…`.

**Before (XCII.655):** 0/5 register-permutation variants kernel-checked (all 5 residual-goals, MissingVerdict).
**After (XCII.661):** 1/5 kernel-checked (variant 000), 4/5 residual-goals with one precise named layout residual (code-span `128` in `CMADD_NO_BOUND` vs variant query span `0x7f`). No register-role failure remains in variants 001–004 before that bound step.

## 6. Construction-record validation and refresh

Initial check after editing the template and `cmadd.rs`:

```text
$ python3 tools/evidence_dimensions.py --check-construction-record research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json
refused 1
  refuse evidence[10]-sha256-mismatch:tools/cmadd_tactic_template.ml:claimed=456252e7…:actual=594a8299…
  refuse evidence[13]-sha256-mismatch:src/tools/arith_derive/cmadd.rs:claimed=96d51785…:actual=cb7a033e…
```

The documented recompute path was tested on a scratch copy with the existing XCII.635 sealed verdict and emitter answer:

```text
$ python3 tools/evidence_dimensions.py --recompute-construction-record .bench/xcii661/test.record.json \
    --verdict .bench/xcii635/sealed_emitted3.log --answer .bench/xcii635/emitted3.answer \
    --evidence-dimensions-out .bench/xcii661/test-ev.csv --hand-choices-out .bench/xcii661/test-hc.csv
recompute: refused classification:derived-evidence-not-in-answer:P0
```

Inspection of `tools/evidence_dimensions.py` shows `_hand_authored_text_inventory` is madd-only (`MADD_PASS_CARRIES`/`findshape`); running the recompute on this cmadd record would drop its four hand-authored text entries and change `hand_choices.count` from 4 to 0, which this task forbids. Therefore the record was refreshed deterministically (script under `.bench/xcii661/refresh_construction_record.py`, not tracked): only the two stale source-evidence sha256 values were recomputed from the actual files, the shifted source-line references were updated, and no hand-choice states/count/items or historical receipts were changed. The construction `hand-choices.csv` ledger was regenerated through the tool's own `evidence_dimensions._regenerate_hand_choices_ledger`.

Refresh details:

```text
tools/cmadd_tactic_template.ml: 456252e74ee8c0a6bf2fa86a895612829ab5f8971b8f7150203fe236ee98ac9f -> 594a82994ec6074f6389c1e6c37eb03c179b519ed2cb94987d422657c794ad82
src/tools/arith_derive/cmadd.rs: 96d51785715395bd4d7a1d4fed6261f0b70f08209c9afa59162419975e23aa25 -> cb7a033e95405546c82ff0a169dccb0b98188f068de091a010488541086756dc
construction record sha256: 7f3b7717fbf2d29303b253ec9ae67f65a8b2ccaf0516d46e188494ad870ab532
hand-choices.csv sha256: 3c8a933e5c0e6dd4d3ac60c98d022e21ce7bdcb7a9b8fdec7b0d10d0e8c88c37
hand-choice count before/after: 4 / 4 (4 routine-specific hand-authored texts + 0 still-hand-supplied)
```

Post-refresh validation: `--check-construction-record` prints `admitted 1` (rc=0) and `tools/hand_choices.py` still reports `x86 cmadd: 4 routine-specific hand-authored texts + 0 still-hand-supplied historical items` (rc=0).

## 7. Files changed

- `src/tools/arith_derive/cmadd.rs` — typed register roles, structural decoder, validation, placeholder expansion.
- `src/tools/arith_derive/mod.rs` — exports.
- `src/tools/emit.rs` — route wiring to the decoder.
- `tools/cmadd_tactic_template.ml` — standalone `R10`/`R11`/`RBX` register constants replaced by `@@CMADD_I@@`/`@@CMADD_H@@`/`@@CMADD_R@@`.
- `tests/tools_arith_derive.rs` — decode/refusal/emission tests + size assertion.
- `research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json` — stale source-evidence hashes/line refs refreshed; hand-choice count preserved.
- `research/axis-a/construction-records/hand-choices.csv` — regenerated record digest only.
- New: `research/receipts/xcii661-cmadd-register-roles.md` — this receipt.

No library file was modified; `CMADD_REGS` already covers all five permutations. No `TODO.md`, README/CHANGELOG, coverage/evidence ledger cell, `research/sealed/**`, historical receipt, or `.bench` tracked file was modified. Scratch is under `.bench/xcii661/**`.

## 8. Honesty and limits

- This is **development-corpus mutation robustness only**: five register permutations of one shipped `x86.bignum_cmadd` routine, not benchmark coverage, not blind synthesis or independent construction, and no benchmark coverage claim is made.
- Before/after kernel counts are scoped to the XCII.655 register-permutation population (5 variants) under the XCII.661 debug emitter; no schedule-reordering or instruction-substitution re-run is claimed here (that is T11.107.2).
- Variant 000's `ObjectMismatch` admission refusal is expected: the adjudicator's expected object digest is the original task's, while the verdict is bound to variant object `9b60132d…`. It is recorded separately from proof outcome.
- Variants 001–004 do **not** fail on a stale register role; they fail at the first code-span bound because the committed `CMADD_NO_BOUND` lemma in `tools/cmadd_library_check.ml` hard-codes `nonoverlapping_modulo (2 EXP 64) (pc,128)`, while the generator's shorter variant objects (text size `0x83` full / strip 4 = ret at `0x7e`, query span `0x7f` = 127) only assume `(pc,127)`. This is a separate layout-constant limit in the library lemma; it was not weakened or altered in this register-role task (the library scope was for register sets only), and it is the exact residual to address if a follow-up wants 5/5. Original answer byte-identity constrained template text not to change beyond register placeholders.
- The template still contains label/identifier strings embedding old names (`R11V`, `R10_3RAW`, etc.); they are tactic labels, not HOL register constants, and each definition/use pair was left intact. The standalone register constants were replaced and checked to have zero residual standalone `R10`/`R11`/`RBX`.
- The construction-record refresh was deterministic and minimal because the documented recompute path currently refuses this record's classification format and its madd-only inventory would zero the cmadd hand-authored-text count; this deviation is stated explicitly with the attempted command and refusal.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=6 elapsed_s=444.286 max_session_s=125.465 nonzero_rc=6
<!-- END TEKMERION_HARNESS_SESSIONS -->
