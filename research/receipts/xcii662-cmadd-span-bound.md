# XCII.662 / T11.107.3 — generalize the `cmadd` code-span bound

- **Date:** 2026-12-15
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging` at `a12db6a` (working tree clean at dispatch; no commit, push, tag, branch switch or new branch was made by this task)
- **Task:** P0 T11.107.3 — generalize the `cmadd` nonoverlapping code-span bound so register-renamed variants with spans other than 128 close, while the original emitted answer stays byte-identical (`316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4`, 249,701 bytes).

## 0. Result in one line

The `cmadd` route now decodes the statement's nonoverlapping code span into `Spec.code_bytes` and emits a proved span-specific `CMADD_NO_BOUND_SPAN` helper (using existing `NONOVERLAPPING_IMP_SMALL_2`, no new axioms/hypotheses, mask `1,2,3`) for spans other than 128, while the span-128 path expands to exactly the old template bytes. Two literal decimal `read RIP` checkpoints in the template that also blocked the shorter variants were replaced by decimal-valued placeholders that expand identically for the original. The original answer is byte-identical (`316f7887…`, 249,701 B, `cmp` identical to `research/axis-a/observations/x86__bignum_cmadd__BIGNUM_CMADD_CORRECT/answer.fed`), and the five XCII.655 register-permutation variants move from **1/5** (XCII.661) to **5/5 kernel-checked** (`status=checked hyp=0 frees=0 axiom_mask=1,2,3`, each verdict bound to the variant object). Admission refusals remain expected and are recorded separately: variant 000 `ObjectMismatch`; variants 001–004 `ConclusionMismatch` (their shorter queries declare `pc + 0x7d`, digest `a1e68293…`, versus the independently prepared original digest `ee62603c…`). No coverage or synthesis claim is made.

## 1. Resource record

At dispatch:

```text
$ free -g
              total        used        free      shared  buff/cache   available
Mem:            125          29          91           0           5          96
Swap:           125          81          44
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme0n1p1  1.3T  1.1T  153G  88% /mnt/1tb_kingston
```

After the final test/clippy runs:

```text
$ free -g | head -2
              total        used        free      shared  buff/cache   available
Mem:            125          28          96           0           2          97
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme0n1p1  1.3T  1.1T  153G  88% /mnt/1tb_kingston
```

- Every cargo build/test/clippy and every emitter/kernel command used `tools/cap.sh` (12G cap; one HOL process at a time).
- No cap fired. Largest sampled group RSS was `sampled_group_peak_rss_kb=8016560` during a test compile (8.0 GB < 12 GB); clippy peak was 2,888,944 kB; each outer kernel capture sampled ~35,000 kB and each inner HOL kernel process peaked at ≤ 364,556 kB.
- Free disk stayed at 153 GB (> 3 GB floor). All scratch logs/answers/workdirs live under git-ignored `.bench/xcii662/**`.
- Tracked files changed are all well below 8 MiB (largest is `src/tools/emit.rs`, 1,951,523 bytes; template 242,519 bytes; this receipt far smaller).

## 2. Decoded span / `Spec.code_bytes`

- `Spec.code_bytes` already carried the parsed statement's nonoverlapping code span on the `parse_spec` path. The variable-length `madd`/`cmadd` route reaches `cmadd_principal_answer_tactic` through `parse_short_spec`, which previously hard-coded `code_bytes: 0`. `parse_short_spec` now sets:
  `code_bytes = parse_nonoverlapping(query).map(|no| no.code_bytes).unwrap_or(0)`.
- Decoded spans for this population: original query `.bench/xcii522/cmadd.statement.txt` `(word pc,0x80)` → 128; variant 000 query `0x80` → 128; variants 001–004 queries `(word pc,0x7f)` → 127.
- Fail-closed: a span of `0` (absent or symbolic `LENGTH ...`) is refused by `cmadd_code_span` with `the cmadd code span is zero or unavailable; a concrete statement nonoverlapping span is required`; a span above `CMADD_MAX_CODE_SPAN = 1 << 30` is refused with `the cmadd code span … exceeds the accepted maximum …`. Both `cmadd_route_tactic_from_repo` and `cmadd_assembled_answer_from_repo` call this check; the new unit test covers `0`, `CMADD_MAX_CODE_SPAN + 1`, and helper generation for the same cases.

## 3. Template, replacement and helper proof (exact text)

### 3.1 Template changes (`tools/cmadd_tactic_template.ml`)

- All 12 calls to the bound lemma (lines 212, 777, 1047, 1440, 1715, 1865, 2021, 2291, 2561, 3086, 3281, 3425) had `CMADD_NO_BOUND` replaced by the placeholder `@@CMADD_NO_BOUND@@`.
- Layout audit: the only other hard-coded layout offsets found were three decimal `read RIP` checkpoints: line 1917 and 3477 `read RIP s3 = word (pc + 117)` and line 2589 `read RIP s10 = word (pc + 78)`. They are the original decoded `tail_test` (`0x75` = 117) and `principal_test` (`0x4e` = 78) offsets; for variants 001–004 they are 116 and 77. They were replaced by `pc + @@CMADD_TAIL_TEST_DEC@@` (2 occurrences) and `pc + @@CMADD_TEST_DEC@@` (1 occurrence), expanded from the already-decoded test offsets in decimal. These are the only literal `pc + <number>` forms; all other offsets use existing placeholders.
- `grep -nE '\b128\b|0[xX]80\b|\b0x7[fF]\b' tools/cmadd_tactic_template.ml` returns nothing. In `tools/cmadd_library_check.ml` the only such constants are in the committed `CMADD_NO_BOUND` proof (lines 227–239: `(pc,128)`, `128 + 8 * p`, `128`), which was **not modified**.
- Template hashes/sizes: before `594a82994ec6074f6389c1e6c37eb03c179b519ed2cb94987d422657c794ad82`, 242,415 bytes; after `ff4ea0139c6b73d2ded2bd03f8f672fcae6eaf4cba033dfd4f098173516620e1`, 242,519 bytes. Reverting the three placeholder classes in the final template (`@@CMADD_NO_BOUND@@` → `CMADD_NO_BOUND`, `@@CMADD_TAIL_TEST_DEC@@` → `117`, `@@CMADD_TEST_DEC@@` → `78`) reproduces `HEAD:tools/cmadd_tactic_template.ml` byte-for-byte (`.bench/xcii662/verify_final_template_revert.py`: `final template reversion to HEAD: identical`).

### 3.2 Substitution and assembly

- `arith_derive::CmaddTacticParams` gains `code_span: usize`; `cmadd_route_tactic_from_repo` substitutes `@@CMADD_NO_BOUND@@` with `CMADD_NO_BOUND` when `code_span == 128` and `CMADD_NO_BOUND_SPAN` otherwise, and substitutes `@@CMADD_TEST_DEC@@` / `@@CMADD_TAIL_TEST_DEC@@` with the decoded decimal `principal_test` / `tail_test`.
- `cmadd_assembled_answer_from_repo` gains `code_span: usize`. For span 128 it emits **nothing extra** and rejects a tactic that mentions `CMADD_NO_BOUND_SPAN`; for other spans it requires the tactic to use `CMADD_NO_BOUND_SPAN`, rejects one that still calls `CMADD_NO_BOUND)`, and inserts the helper phrase immediately after the m1 library chain and before the register lists (in scope of the route tactic). Emit.rs passes `spec.code_bytes` / `info.spec.code_bytes`.

### 3.3 Helper proof for span 127 (exact answer text)

Emitted phrase in `.bench/xcii662/ans/reg_001.answer` lines 669–681 (generalised by numeral substitution for any accepted span):

```text
let CMADD_NO_BOUND_SPAN = prove
 (`!pc z p:num.
     nonoverlapping_modulo (2 EXP 64) (pc,127) (z,8 * p) /\ 0 < p
     ==> 8 * p < 2 EXP 64`,
  REPEAT GEN_TAC THEN STRIP_TAC THEN
  SUBGOAL_THEN `127 + 8 * p <= 2 EXP 64` ASSUME_TAC THENL
   [ MATCH_MP_TAC (ISPECL [`2 EXP 64`; `pc:num`; `127`; `z:num`; `8 * p`] NONOVERLAPPING_IMP_SMALL_2) THEN
     REPEAT CONJ_TAC THENL
      [ FIRST_ASSUM ACCEPT_TAC ;
        CONV_TAC NUM_REDUCE_CONV ;
        CONV_TAC NUM_REDUCE_CONV ;
        ASM_ARITH_TAC ] ;
     ASM_ARITH_TAC ]) in
```

Result: the exact tactic compiled in HOL inside the sealed capture for variants 001–004; each reached `===VERDICT=== status=checked … hyp=0 frees=0 axiom_mask=1,2,3` with `===CLOSED===`. No library file was edited; the mask remains `[1,2,3]`.

## 4. Original answer byte identity

After the final source edits (`tools/cmadd_tactic_template.ml`, `src/tools/arith_derive/cmadd.rs`, `src/tools/arith_derive/mod.rs`, `src/tools/emit.rs`), `cargo build --offline` (capped, rc=0) built the debug emitter with sha `1bea481385a9e33115b0e41d82da1f52a4f9c91560690dc0248f6b001cfe266c`:

```text
$ target/debug/emit_x86 --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
    --query .bench/xcii522/cmadd.statement.txt \
    --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --mode answer --out .bench/xcii662/ans/original.answer
ROUTE_REASON reason=cmadd-principal-answer bytes=218680
wrote .bench/xcii662/ans/original.answer mode=answer task=x86.bignum_cmadd.BIGNUM_CMADD_CORRECT entry=0 last=41 neg=false accumulate=[] bytes=249701
$ sha256sum .bench/xcii662/ans/original.answer
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/xcii662/ans/original.answer
$ wc -c .bench/xcii662/ans/original.answer
249701 .bench/xcii662/ans/original.answer
$ cmp .bench/xcii662/ans/original.answer research/axis-a/observations/x86__bignum_cmadd__BIGNUM_CMADD_CORRECT/answer.fed
cmp_identical
```

The same original hash/size is asserted by the existing live emitter test. (After `cargo test` rebuilt `CARGO_BIN_EXE` into `target/debug/emit_x86` with sha `6d583d1e…`, a recheck emission of original and variant 001 produced byte-identical answers `316f7887…` and `0f8be732…`.)

## 5. Tests and checks (verbatim)

All cargo commands used `tools/cap.sh` with 12G, sequential (one command at a time).

### 5.1 `cargo test --offline --test tools_arith_derive`

```text
$ tools/cap.sh --timeout 1800 12G -- cargo test --offline --test tools_arith_derive
     Running tests/tools_arith_derive.rs (target/debug/deps/tools_arith_derive-5903b6ac4cbcd953)

running 182 tests
...
test the_cmadd_code_span_bound_follows_the_decoded_statement_span ... ok
test xcii655_cmadd_register_permutations_emit_with_their_decoded_roles ... ok
...
test result: ok. 182 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.25s

cap.sh: group=492061 rc=0 sampled_group_peak_rss_kb=5899212 max_process_vmhwm_kb=4984720 elapsed_s=87.674
```

### 5.2 `cargo test --offline --test tools_emit`

```text
$ tools/cap.sh --timeout 1200 12G -- cargo test --offline --test tools_emit
     Running tests/tools_emit.rs (target/debug/deps/tools_emit-cc2ad185f15b1b76)

running 18 tests
...
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.57s

cap.sh: group=495840 rc=0 sampled_group_peak_rss_kb=173576 max_process_vmhwm_kb=57760 elapsed_s=0.943
```

### 5.3 `cargo test --offline --lib tools::emit`

First invocation compiled 1m13s and passed 249 tests; output was too long, so the command was rerun to a scratch log for an exact result/cap line (binary already built):

```text
$ tools/cap.sh --timeout 2400 12G -- cargo test --offline --lib tools::emit > .bench/xcii662/logs/test_lib_tools_emit.log 2>&1
$ head -1 .bench/xcii662/logs/test_lib_tools_emit.log; tail -3 .bench/xcii662/logs/test_lib_tools_emit.log
Finished `test` profile [optimized + debuginfo] target(s) in 0.04s
test result: ok. 249 passed; 0 failed; 0 ignored; 0 measured; 787 filtered out; finished in 0.28s

cap.sh: group=498019 rc=0 sampled_group_peak_rss_kb=9520 max_process_vmhwm_kb=11624 elapsed_s=0.378
```

### 5.4 `cargo clippy --offline --all-targets -- -D warnings`

```text
$ tools/cap.sh --timeout 1200 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.5.4 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.54s
cap.sh: group=498317 rc=0 sampled_group_peak_rss_kb=2888944 max_process_vmhwm_kb=1140704 elapsed_s=4.602
```

`rustfmt --edition 2021 --check` on the four changed Rust files returned rc=0.

### 5.5 Construction-record, hand choices and dashboard

```text
$ python3 tools/evidence_dimensions.py --check-construction-record research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json
construction_record x86.bignum_cmadd.BIGNUM_CMADD_CORRECT
  sha256 e088f7949fa66c2dd10a0729fbc2dc44e9582b8f9d3ffbb12930fa10bd3e75a9
  method templated
  answer_sha256 316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4
  conclusion_sha256 ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e
  hand_choices_count 4
  hand_choices_items 4 derived=4 no_longer_needed=0 still_hand_supplied=0
  hand_authored_texts 8 routine_specific=4
admitted 1

$ python3 tools/hand_choices.py
x86 cmadd: 4 routine-specific hand-authored texts + 0 still-hand-supplied historical items (4 derived, 0 no longer needed of 4)
...
TOTAL: 5 hand choice(s) across 2 record(s) (5 routine-specific hand-authored texts + 0 still hand-supplied historical items; 17 derived, 5 no longer needed; historical 15 premises + 7 terminal-stitch facts)
```

Construction-record refresh (deterministic, script `.bench/xcii662/refresh_construction_record.py`, not tracked): updated the two stale source-evidence sha256 values (`tools/cmadd_tactic_template.ml` `594a8299…`→`ff4ea013…`; `src/tools/arith_derive/cmadd.rs` `cb7a033e…`→`8b2c91e8…`), updated the cmadd source-line references to the current line ranges (register roles 248–455, assembly 663–721, emit call sites 27504–27519 / 38834–38846), and regenerated `research/axis-a/construction-records/hand-choices.csv` through `evidence_dimensions._regenerate_hand_choices_ledger` (new sha `bd5389937ea842fb9340ff5f1de4e76ae4f6027050ae1dd9062ea28568d852e3`). No hand-choice state/count/items were changed; count remains 4.

`python3 tools/research_dashboard.py --check` reports:

```text
DRIFT: research/DASHBOARD.md does not match canonical sources (run tools/research_dashboard.py)
DRIFT: research/dashboard.json does not match canonical sources (run tools/research_dashboard.py)
```

This is pre-existing unrelated drift (XCII.661 noted TODO-count drift); `git status`/`git diff` confirm the generated dashboard files were not touched. No TODO.md, README/CHANGELOG, coverage/evidence ledger cell, `research/sealed/**`, historical receipt, or `.bench` tracked file was modified.

## 6. Five XCII.655 register-permutation variants: emitter and kernel

### 6.1 Emission (final debug emitter sha `1bea4813…`)

Command form (`<idx>` = 000..004):

```sh
target/debug/emit_x86 --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
  --query .bench/xcii655/query/register_permutation_<idx>.query \
  --object .bench/s2n-bignum/x86/generic/bignum_cmadd_xcii655_register_permutation_<idx>.o \
  --mode answer --out .bench/xcii662/ans/reg_<idx>.answer
```

The object path is the staged copy under `.bench/s2n-bignum/...`, byte-identical to `.bench/xcii655/obj/register_permutation_<idx>.o` (sha256 verified: 000 `9b60132d…`, 001 `c58e0315…`, 002 `edb074c2…`, 003 `37cbf45d…`, 004 `f1d4b443…`); the emitter refuses an object outside `.bench/s2n-bignum`, so the staged copy was used, as in XCII.655/XCII.661.

| idx | decoded `(i,h,r)` | decoded span | route bytes | answer sha256 | answer bytes |
|---|---|---|---|---|---|
| 000 | `R11,R10,RBX` | 128 | 218680 | `c2c53d2f4a0e44146f5823e1e3488aebda57a963bb9af080a6443023ad816841` | 249701 |
| 001 | `RBX,R10,R11` | 127 | 218740 | `0f8be7325c4a69779172ba54a89ca56fed63578a0a7abe65ff43613cdd32f57c` | 250286 |
| 002 | `RBX,R11,R10` | 127 | 218740 | `73fc3c02ead308e6658dc7781858aa2df1fec154dfde80b8210aae99eb04863e` | 250286 |
| 003 | `R10,RBX,R11` | 127 | 218740 | `792dd46c22a88f8916079b63f08798fd89d32372d0717782d6cc50e90704c658` | 250286 |
| 004 | `R11,RBX,R10` | 127 | 218740 | `eb5d8640a7c398aa4402e40e306352e52eaed11cdd5023bbaf3fd74633d8648d` | 250286 |

Variant 000's answer hash is unchanged from XCII.661; variants 001–004 grew from 249,701 to 250,286 bytes (+60 bytes for the 12 bound-name substitutions + 525-byte helper phrase).

### 6.2 Kernel runs (sequential, one at a time)

Command form used for each variant (absolute `--workdir`; inner cap ledgers land in `$workdir/.bench/xcii662/sessions.jsonl`, outer cap ledger is `.bench/xcii662/sessions.jsonl`):

```sh
TEKMERION_CAP_LEDGER=.bench/xcii662/sessions.jsonl \
  tools/cap.sh --timeout 900 12G -- tools/sealed_capture.sh \
    --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --arch x86 \
    --statement .bench/xcii655/query/register_permutation_<idx>.query \
    --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_cmadd_xcii655_register_permutation_<idx>.o \
    --answer .bench/xcii662/ans/reg_<idx>.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 900 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii662/sealed_reg_<idx>
```

Diagnostic intermediate result (not a final variant run): after the span-bound helper was added but before the decimal test-offset placeholders, variant 001 passed the bound step and reached two new named residuals in its template checkpoints: `ASM_EXACT_MISS: read RIP s10 = word (pc + 78)` (`CMADD_PRES_FAIL: Failure("ASM_EXACT_MISS")`) and `ASM_EXACT_MISS: read RIP s3 = word (pc + 117)` (`CMADD_TPRES_FAIL: Failure("ASM_EXACT_MISS")`). This identified the hard-coded decimal test offsets described in §3.1. That diagnostic run is the first record in `.bench/xcii662/sessions.jsonl` (outer `rc=5`, `elapsed_s=104.064`); it is superseded by the final run below.

Final 5-variant table (each verdict line exact, bound to its variant object):

| idx | before (XCII.661) | after status / verdict line | admission class | kernel rc |
|---|---|---|---|---|
| 000 | checked (ObjectMismatch) | **checked**: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=9b60132d2d5603c44581dfd9e817113d93cbb6f716179694c4aba493d1d5fe9d` (`===CLOSED===`) | `ObjectMismatch { expected: "88cf174a…", found: "9b60132d…" }` | 0 |
| 001 | residual-goals (span 128 vs 127) | **checked**: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=a1e68293f7cb6b1acbdfe6d49d92d41eb1f76e5cd78d080e43007a39c54d6d46 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=c58e0315c71e815f592a94fa0215901e11e0c001682a067ff6ef86cd512b20b6` (`===CLOSED===`) | `ConclusionMismatch { expected: "ee62603c…", found: "a1e68293…" }` | 0 |
| 002 | residual-goals (span 128 vs 127) | **checked**: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=a1e68293f7cb6b1acbdfe6d49d92d41eb1f76e5cd78d080e43007a39c54d6d46 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=edb074c2edace6cbfc431fba6ac54b8178dfa5ada8899c45ce36c0f67869bcab` (`===CLOSED===`) | `ConclusionMismatch` | 0 |
| 003 | residual-goals (span 128 vs 127) | **checked**: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=a1e68293f7cb6b1acbdfe6d49d92d41eb1f76e5cd78d080e43007a39c54d6d46 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=37cbf45dd65653732983b87f36a027ddc9e41b409f0eccad0117ac7214a59f75` (`===CLOSED===`) | `ConclusionMismatch` | 0 |
| 004 | residual-goals (span 128 vs 127) | **checked**: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=a1e68293f7cb6b1acbdfe6d49d92d41eb1f76e5cd78d080e43007a39c54d6d46 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=f1d4b44379913436c86beb9b8449cf26073b3fa45452d948ce1d3aa67e749815` (`===CLOSED===`) | `ConclusionMismatch` | 0 |

Outer cap lines (verbatim, final runs):

```text
000: cap.sh: group=463231 rc=5 sampled_group_peak_rss_kb=35292 max_process_vmhwm_kb=6156 elapsed_s=125.537
001: cap.sh: group=456000 rc=5 sampled_group_peak_rss_kb=39360 max_process_vmhwm_kb=13696 elapsed_s=124.773
002: cap.sh: group=470319 rc=5 sampled_group_peak_rss_kb=39396 max_process_vmhwm_kb=6288 elapsed_s=125.602
003: cap.sh: group=477578 rc=5 sampled_group_peak_rss_kb=39276 max_process_vmhwm_kb=6264 elapsed_s=125.731
004: cap.sh: group=484684 rc=5 sampled_group_peak_rss_kb=35084 max_process_vmhwm_kb=6172 elapsed_s=124.109
```

Inner HOL kernel cap lines (verbatim, last line of each workdir ledger):

```text
000: cap.sh: group=464128 rc=0 sampled_group_peak_rss_kb=363900 max_process_vmhwm_kb=363900 elapsed_s=111.724
001: cap.sh: group=457100 rc=0 sampled_group_peak_rss_kb=364556 max_process_vmhwm_kb=364556 elapsed_s=110.750
002: cap.sh: group=471239 rc=0 sampled_group_peak_rss_kb=364064 max_process_vmhwm_kb=364064 elapsed_s=111.639
003: cap.sh: group=478498 rc=0 sampled_group_peak_rss_kb=363876 max_process_vmhwm_kb=363876 elapsed_s=111.794
004: cap.sh: group=485587 rc=0 sampled_group_peak_rss_kb=363804 max_process_vmhwm_kb=363804 elapsed_s=110.320
```

Admission note: the XCII.655 generated queries keep the independently prepared original expected statement/object digests in the adjudicator. Variant 000 has the original conclusion but a different object, so admission refuses it as `ObjectMismatch`. Variants 001–004 have the shorter post-state exit `pc + 0x7d` (instead of `pc + 0x7e`), so their checked conclusion digest is `a1e68293…` and admission refuses as `ConclusionMismatch`. In both cases the kernel verdict is `status=checked hyp=0 frees=0 axiom_mask=1,2,3` bound to the variant object; these are identity refusals, not proof failures.

**Before (XCII.661):** 1/5 kernel-checked (variant 000).
**After (XCII.662):** **5/5 kernel-checked** (variants 000–004), all `hyp=0 frees=0 axiom_mask=1,2,3`; no residual goals remain in any of the five.

## 7. Files changed

- `src/tools/arith_derive/cmadd.rs` — `CMADD_MAX_CODE_SPAN`, `code_span` parameter, `cmadd_code_span` fail-closed validation, `cmadd_span_bound_lemma`, bound-name substitution, decimal test-offset placeholders, conditional helper injection and tactic/bound consistency check.
- `src/tools/arith_derive/mod.rs` — export `cmadd_span_bound_lemma`, `CMADD_MAX_CODE_SPAN`.
- `src/tools/emit.rs` — `parse_short_spec` carries the statement's decoded `code_bytes`; pass `code_span`/`info.spec.code_bytes` into tactic params and answer assembly.
- `tools/cmadd_tactic_template.ml` — 12 `CMADD_NO_BOUND` → `@@CMADD_NO_BOUND@@`; 3 decimal test-offset literals → `@@CMADD_TAIL_TEST_DEC@@` / `@@CMADD_TEST_DEC@@` placeholders (original reversion byte-identical).
- `tests/tools_arith_derive.rs` — new span-substitution/refusal test; extended XCII.655 emission test with per-variant bound/helper and decoded offset assertions; `code_span` in existing params.
- `research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json` — source-evidence hashes/line refs refreshed; hand-choice count unchanged (4).
- `research/axis-a/construction-records/hand-choices.csv` — regenerated record digest only.
- New: `research/receipts/xcii662-cmadd-span-bound.md` — this receipt.

No library file (`tools/cmadd_library_check.ml`, `tools/cmadd_m1_library_check.ml`) was modified. No `TODO.md`, README/CHANGELOG, canonical coverage/evidence ledger cell, `research/sealed/**`, historical receipt, or `.bench` tracked file was modified. Scratch is under `.bench/xcii662/**`.

## 8. Honesty and limits

- This is **development-corpus mutation robustness only**: five register permutations of one shipped `x86.bignum_cmadd` routine, using the existing XCII.655 objects/queries under a debug emitter; it is not benchmark coverage, not blind synthesis, not an independent construction, and no coverage or synthesis claim is made.
- The span bound is generalised only through the existing prelude lemma `NONOVERLAPPING_IMP_SMALL_2`; the generated helper contains no `MESON`, no new axiom, no new hypothesis, and the verdicts carry the unchanged axiom mask `1,2,3` with `hyp=0 frees=0`. The committed library lemma `CMADD_NO_BOUND` was left untouched.
- A second length-dependent template defect was found while validating the four shorter variants: three literal decimal test-offset checkpoints (`117`/`78`) blocked them after the span bound was fixed. They were diagnosed (`ASM_EXACT_MISS` at `read RIP s3/s10`) and replaced by decimal placeholders that expand to the identical original bytes; this is reported explicitly because the task asked that any other blocking layout constant be diagnosed and stated.
- Admission refusals are reported separately: `ObjectMismatch` for 000 and `ConclusionMismatch` for 001–004 are expected identity refusals from independently prepared original expectations, not proof failures. No evaluator admission or benchmark coverage is claimed for the variants.
- The root session ledger `.bench/xcii662/sessions.jsonl` includes one superseded diagnostic capture of variant 001 from before the offset-placeholder fix; the footer below summarizes all capped capture sessions recorded in that ledger, including the six outer captures (diagnostic + five final). Per-variant inner compile/link/kernel sessions are in each `sealed_reg_<idx>/.bench/xcii662/sessions.jsonl`.
- The construction-record refresh was deterministic and minimal (same documented reason as XCII.661: the recompute path refuses this record's classification format and its madd-only inventory would zero the cmadd hand-authored-text count); only stale hashes and line references were refreshed and the ledger was regenerated by the tool's own function.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=6 elapsed_s=729.816 max_session_s=125.731 nonzero_rc=6
<!-- END TEKMERION_HARNESS_SESSIONS -->
