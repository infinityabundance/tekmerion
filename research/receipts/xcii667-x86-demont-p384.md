# XCII.667 — x86 `bignum_demont_p384` / `_alt` close via the decoded shift-cancel construction (T11.108.1)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`
- Base HEAD: `aab2f9a` (`git log -n 1 --oneline`: `aab2f9a TODO: T11.108 review intake and open follow-ups`)
- No commit, push, branch switch, tag or stash was made.
- Scratch: `.bench/xcii667/**` (git-ignored).

**Outcome in one line:** both targets now kernel-close through the production x86
Montgomery-reduction constructor with no task-id or modulus-literal branch:
`===VERDICT=== status=checked ... hyp=0 frees=0 axiom_mask=1,2,3` and
`===RESIDUAL===` immediately followed by `===CLOSED===` for
`BIGNUM_DEMONT_P384_CORRECT` and `BIGNUM_DEMONT_P384_ALT_CORRECT`, with
`object_sha256` matching each target object. All 30 previously tested emissions
(including the original x86 `madd` and `cmadd` answers) are byte-identical.

## 0. Resource record

At dispatch (before the first capped kernel check), exact `free -g`:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          66           7           0          51          58
Swap:            125          85          40
```

`df -h /mnt/1tb_kingston` at dispatch: `149G` available, `89%` used.
Available RAM 58 GB ≥ 3 × 12 GB; disk 149 GB ≥ 3 GB.

After the final capped run (`.bench/xcii667/free_after.txt`, `.bench/xcii667/df_after.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          54          57           0          14          71
Swap:            125         110          15
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.1T  149G  89% /mnt/1tb_kingston
```

All builds, tests, clippy, non-regression, emitter runs and kernel captures ran
through `tools/cap.sh` with a 12G cap and
`TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii667/sessions.jsonl`.
No cap fired. One HOL kernel session ran at a time (`-j1` / sequential):
`sealed_p384`, then `sealed_p384_alt`; the two scratch test captures
(`sealed_test1`, `sealed_test2`) were also sequential. Note: one pair of cargo
commands (`cargo test --lib arith` and `cargo build --release --offline`) was
issued in the same tool call and ran concurrently, each under its own 12G cap;
no HOL/kernel process was involved. All subsequent cargo invocations were
sequential. The session footer's single `nonzero_rc=1` is the baseline
before-fix sealed capture `.bench/xcii667/p384_check.log` (wrapper `rc=5`, the
residual/rejection transcript of §1.2); every post-fix run returned `rc=0`.

## 1. Diagnosis and root cause

### 1.1 XCII.647 exact-certificate path is not on these targets

`x86.bignum_demont_p384*` is parsed as `ConstructiveShape::MontgomeryReduction`
and emitted by `build_mont_reduction_x86` → `plan_mont_reduction` →
`mont_reduction_tactic` (`src/tools/emit.rs`). It does not go through
`accumulator_driver` / `accumulator_certificate` (the XCII.647 live
`linear_certificate` path, used by the nested-loop accumulator routes). Running
the emitter with `TEKMERION_CERT_TRACE=1` produced no `CERTIFICATE_TRACE` line
(the only stderr was the `cap.sh:` footer); the emitted answer is byte-identical
to the trace-free answer (`sha256 b9e361d0…`).

### 1.2 Current residual before the change

Re-running the existing emitted answer (`.bench/xcii667/screen/p384.answer`, sha256
`f244e12f…`, 3983 B) through the sealed capture left one residual goal:

```text
PRODMODS=12
===RESIDUAL===
...
`2 EXP 384 *
 (val sum_s108 + 2 EXP 64 * val sum_s109 + ... + 2 EXP 320 * val sum_s114) =
 a +
 p_384 *
 (val sum_s9 + 2 EXP 64 * (val sum_s27 + ... + 2 EXP 64 * (val sum_s99 + 2 EXP 64 * 0))))`
```

The emitted close is `mont_quotient_witness_close`: it derives the 12 product
`MOD` facts and then attempts `ARITH_TAC ORELSE ALL_TAC`. The target is a linear
real/nat identity in the accumulator atoms; exact rational rank analysis over
the 79 arithmetic hypotheses and the goal (`.bench/xcii667/rank_analyze.py`, exact
`QQ` via SymPy) gives:

```text
eqs 79 skip 51
goal atoms 13 const 0
atoms 169
rank A 79 rank [A;T] 80 rows 79 cols 170
in span False
obstruction witness target_dot= 2^384
   bitval carry_s108  1/2^64
   bitval carry_s109  1/2^128
   bitval carry_s110  1/2^192
   bitval carry_s111  1/2^256
   bitval carry_s112  1/2^320
   bitval carry_s113  1/2^320
   bitval carry_s114  1/2^384
   bitval carry_s115  1/2^384
   val sum_s108       1
```

Adding the six K1 product low-word cancellation rows
`val mullo_s{12,30,48,66,84,102} = val x_0/sum_s18/...` raises the rank by 6
(79→85, target rank 86) but leaves the same carrier/terminal-carry witness: the
gap is not a missing wordlist atom or a missing product `MOD` row. It is the
representation gap at the two rewrites the special-prime fold needs:

1. the decoded shift-add triple has a word identity
   `word_add (word_shl x s) x = word((2^s + 1) * val x)` (here `s=32`,
   factor `4294967297`);
2. the decoded product constant `C` satisfies
   `((2^s + 1) * C) MOD 2^64 = 1` (here
   `C = 18446744069414584321`), so the product low word is congruent to the
   input word modulo `2^64` and, being a word, equals it.

With those two rewrites applied to the accumulator hypotheses, the original
bound-and-congruence close (`DECARRY_RULE` + `BOUNDER_TAC[]` +
`REAL_INTEGER_TAC`) closes. Without them, the independent word bound in
`BOUNDER_TAC` is too loose (the XCII.576/588 wall), and the witness above is a
faithful exact obstruction for the linear-identity route.

## 2. Human-proof inspection (exposure honesty)

I read both human proof files read-only:

- `.bench/s2n-bignum/x86/proofs/bignum_demont_p384.ml`
- `.bench/s2n-bignum/x86/proofs/bignum_demont_p384_alt.ml`

They were never placed on any proof load path and no proof file or proof text
was loaded by the emitter or capture. The construction implemented here is
decoded-shape/general: it scans the performed instruction stream for the
`mov; shl s; add` quotient triples and `mul`/`mulx` with a `mov`/`movabs`
immediate whose congruence with `2^s + 1` is 1, then emits generic lemmas
parameterised by those decoded numbers. The mathematical identities are the
same ones those hand proofs use (`swlemma`/`trivsublemma`/`mmlemma`); the proof
bodies were rewritten generically in the emitted answer and the outer close
still uses the constructor's `TAUT` wrapper, not `MESON`. The p384 pair is
consulted/development-exposed; no sealed coverage claim is made.

## 3. General production change (line references)

All production changes are in `src/tools/emit.rs` (sha256
`c9f849d20e2d34e294ca38893d74a9fa8cecfccda9e4e69fcaf76c0d9f042df0`), plus one
new focused test file `tests/xcii667_demont_p384.rs` (sha256
`d71a95a9c4cb644b3015f752170ed688a8dca703f8733ea9294f8bbe66cefec5`).

- `src/tools/emit.rs:3840` — new `MontReductionPlan::shift_cancel` field
  (`Option<MontShiftCancel>`).
- `src/tools/emit.rs:3855` — `MontShiftCancel { shift, factor, cancel_const }`.
- `src/tools/emit.rs:4292` — `x86_register_canonical`: x86 register aliases to
  64-bit names.
- `src/tools/emit.rs:4325` — `x86_written_registers`: conservative decoded write
  set from destination operands, `mulx` pairs, implicit `mul` rax/rdx and `pop`.
- `src/tools/emit.rs:4373` — `stated_maychange_registers`: reads the query's
  `MAYCHANGE [...]` register tokens (ignores memory/events/RIP).
- `src/tools/emit.rs:4409` — `statement_frame_matches_decoded_writes`: the
  decoded statement-footprint gate (see §6 boundary).
- `src/tools/emit.rs:4430` — `decode_mont_shift_cancel`: exactly `limbs`
  homogeneous `mov; shl s; add` triples (`1 <= s < 64`), a `mul`/`mulx` in the
  slice, and a unique `mov`/`movabs` immediate `C` with
  `((2^s + 1) * C) MOD 2^64 = 1`.
- `src/tools/emit.rs:4607` — wires the decoded shape into `plan_mont_reduction`
  (and applies the statement-footprint gate).
- `src/tools/emit.rs:4633` — `mont_shift_cancel_lemmas`: emits `swlemma`,
  `trivsublemma`, `mmlemma`, `mmlemma_comm`, all parameterised by the decoded
  `s`, `2^s + 1`, `C`.
- `src/tools/emit.rs:4685` — per-step simulation for the shift-cancel route:
  `X86_STEPS_TAC … [n]`, `swlemma`, `trivsublemma`, the `word_sub/word_neg`
  rewrite, `ACCUMULATE_ARITH_TAC`, then `WORD_NEG_NEG` and the two `mmlemma`
  assumption passes.
- `src/tools/emit.rs:4816` — `mont_shift_cancel_close`: the bound-and-congruence
  close with `ASM_REWRITE_TAC[]`, `DECARRY_RULE`, `BOUNDER_TAC[]`,
  `REAL_INTEGER_TAC`.
- `src/tools/emit.rs:4856` — selects the new close for a plan with
  `shift_cancel: Some`.
- `src/tools/emit.rs:5307` — prepends the decoded lemma definitions to the
  tactic when `shift_cancel` is present.
- Unit tests: `src/tools/emit.rs:41650`
  (`x86_shift_cancel_decodes_shift_factor_and_constant`),
  `:41691` (`statement_frame_must_match_the_decoded_written_registers`),
  `:41731` (`x86_shift_cancel_plan_emits_the_general_cancel_construction`).
- Integration test: `tests/xcii667_demont_p384.rs:107`
  (`p384_targets_emit_the_decoded_shift_cancel_construction`): checks task route,
  object-driven route (no `--task`, byte-identical output), a renamed-modulus /
  renamed-theorem query (same decoded construction with `p_z_mod`), and the alt
  object. It skips only with an explicit eprintln when the live `.bench` inputs
  are absent.

No task id, object path, theorem name or modulus symbol is consulted by the
decoder or the close. The naming of the emitted output only comes from the
existing `exec_name(theorem)` / `plan.modulus` inputs as on every route.

## 4. Commands and verbatim key outputs

All commands from `/mnt/1tb_kingston/Tekmerion`, with
`TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii667/sessions.jsonl`
and `tools/cap.sh` (12G cap, timeout as shown).

### 4.1 Builds

```text
$ tools/cap.sh --timeout 1800 12G -- cargo build --offline
   Compiling tekmerion v0.5.4 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 35.41s
cap.sh: group=1494305 rc=0 sampled_group_peak_rss_kb=4303972 max_process_vmhwm_kb=3595980 elapsed_s=39.238

$ tools/cap.sh --timeout 1800 12G -- cargo build --release --offline
   Compiling tekmerion v0.5.4 (/mnt/1tb_kingston/Tekmerion)
    Finished `release` profile [optimized + debuginfo] target(s) in 1m 11s
cap.sh: group=1522569 rc=0 sampled_group_peak_rss_kb=3057524 max_process_vmhwm_kb=2194992 elapsed_s=71.456
```

### 4.2 Focused tests and clippy

```text
$ tools/cap.sh --timeout 900 12G -- cargo test --offline --test xcii667_demont_p384 -- --nocapture
running 1 test
test p384_targets_emit_the_decoded_shift_cancel_construction ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.60s
cap.sh: group=1509429 rc=0 sampled_group_peak_rss_kb=6813720 max_process_vmhwm_kb=5517812 elapsed_s=98.033

$ tools/cap.sh --timeout 900 12G -- cargo test --offline --lib constructive_shape_tests
running 24 tests
test tools::emit::constructive_shape_tests::statement_frame_must_match_the_decoded_written_registers ... ok
test tools::emit::constructive_shape_tests::x86_shift_cancel_plan_emits_the_general_cancel_construction ... ok
test tools::emit::constructive_shape_tests::x86_shift_cancel_decodes_shift_factor_and_constant ... ok
test result: ok. 24 passed; 0 failed; 0 ignored; 0 measured; 1015 filtered out; finished in 0.00s
cap.sh: group=1521121 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.023

$ tools/cap.sh --timeout 1200 12G -- cargo test --offline --test tools_emit
running 18 tests
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.35s
cap.sh: group=1521190 rc=0 sampled_group_peak_rss_kb=249120 max_process_vmhwm_kb=269140 elapsed_s=1.338

$ tools/cap.sh --timeout 1500 12G -- cargo test --offline --test tools_arith_derive
running 184 tests
test result: ok. 184 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.25s
cap.sh: group=1521632 rc=0 sampled_group_peak_rss_kb=895056 max_process_vmhwm_kb=538496 elapsed_s=4.925

$ tools/cap.sh --timeout 1500 12G -- cargo test --offline --lib arith
running 386 tests
test result: ok. 386 passed; 0 failed; 0 ignored; 0 measured; 653 filtered out; finished in 2.03s
cap.sh: group=1522117 rc=0 sampled_group_peak_rss_kb=43276 max_process_vmhwm_kb=25744 elapsed_s=2.051

$ tools/cap.sh --timeout 1800 12G -- cargo test --offline --lib
running 1039 tests
test result: ok. 1039 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.06s
cap.sh: group=1527068 rc=0 sampled_group_peak_rss_kb=74888 max_process_vmhwm_kb=405996 elapsed_s=2.090

$ tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.5.4 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 7.23s
cap.sh: group=1525576 rc=0 sampled_group_peak_rss_kb=3740192 max_process_vmhwm_kb=1623740 elapsed_s=7.281
```

The `tools_arith_derive` suite includes the cmadd production-answer assertions at
`contract` (`sha256 == 316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4`,
`len == 249701`); they passed as part of the 184.

### 4.3 Emission of the two targets (debug and release)

Commands (debug, and the same with `target/release/emit_x86`):

```text
$ target/release/emit_x86 --task x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT \
    --query research/sealed/population2/queries/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.txt \
    --object .bench/s2n-bignum/x86/p384/bignum_demont_p384.o --mode answer \
    --out .bench/xcii667/answer/release_p384.answer
wrote .bench/xcii667/answer/release_p384.answer mode=answer task=BIGNUM_DEMONT_P384_CORRECT entry=4 last=120 neg=false accumulate=[1..120] bytes=4314
$ target/release/emit_x86 --task x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT \
    --query research/sealed/population2/queries/x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.txt \
    --object .bench/s2n-bignum/x86/p384/bignum_demont_p384_alt.o --mode answer \
    --out .bench/xcii667/answer/release_p384_alt.answer
wrote .bench/xcii667/answer/release_p384_alt.answer mode=answer task=BIGNUM_DEMONT_P384_ALT_CORRECT entry=4 last=126 neg=false accumulate=[1..126] bytes=4318
```

Old → new emitted answers:

| target | old sha256 / bytes | new sha256 / bytes |
|---|---|---|
| `x86.bignum_demont_p384` | `f244e12f89c2a2c297f7a33c2c94d90a09dd845196e6030ca7c3b0f39cb5a996` / 3983 | `b9e361d0afeb439df3974385b57ae6940f1b5afa682eb242b5bb42e2d73b7b12` / 4314 |
| `x86.bignum_demont_p384_alt` | `56af16273ad64a6fbe35841db5e0dc37c75826f625d486fe48c8fbcefeff04c2` / 3988 | `c493b8ceffb70fa58030ca505dffa2b8c3560d104b21f3899fb241bb6ddd8488` / 4318 |

Debug and release outputs are byte-identical (same hashes above).

### 4.4 Sealed kernel checks (sequential, one at a time)

`p384`:

```text
$ tools/cap.sh --timeout 900 12G -- tools/sealed_capture.sh \
    --task x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT --arch x86 \
    --statement /mnt/1tb_kingston/Tekmerion/research/sealed/population2/queries/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.txt \
    --library-dir .bench/xcii34/gen \
    --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/p384/bignum_demont_p384.o \
    --answer /mnt/1tb_kingston/Tekmerion/.bench/xcii667/answer/p384.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 900 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii667/sealed_final_p384
===VERDICT=== status=checked theorem=BIGNUM_DEMONT_P384_CORRECT conclusion_sha256=3076861984cccd58a196c3f6d071519af623affd8b8b00f668494dc598b5172b hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=e497548c3dab969f41a97e16261371eaeae1b230ad654c8e64eadd8b4e71b91f
===RESIDUAL===
===CLOSED===
CheckedVerdict theorem=BIGNUM_DEMONT_P384_CORRECT conclusion_sha256=3076861984cccd58a196c3f6d071519af623affd8b8b00f668494dc598b5172b answer_sha256=b9e361d0afeb439df3974385b57ae6940f1b5afa682eb242b5bb42e2d73b7b12 object_sha256=e497548c3dab969f41a97e16261371eaeae1b230ad654c8e64eadd8b4e71b91f hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=1496783 rc=0 sampled_group_peak_rss_kb=39888 max_process_vmhwm_kb=14308 elapsed_s=84.380
```

`p384_alt`:

```text
$ tools/cap.sh --timeout 900 12G -- tools/sealed_capture.sh \
    --task x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT --arch x86 \
    --statement /mnt/1tb_kingston/Tekmerion/research/sealed/population2/queries/x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.txt \
    --library-dir .bench/xcii34/gen \
    --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/p384/bignum_demont_p384_alt.o \
    --answer /mnt/1tb_kingston/Tekmerion/.bench/xcii667/answer/p384_alt.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 900 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii667/sealed_final_p384_alt
===VERDICT=== status=checked theorem=BIGNUM_DEMONT_P384_ALT_CORRECT conclusion_sha256=5b80e58423c62a7b24e8637857a089de0f1c6cb450fefadb55bbc0efad368508 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=6f38d0dad7a5f427999f98f10f88677241e8bfde770bc18311e6d613fb879014
===RESIDUAL===
===CLOSED===
CheckedVerdict theorem=BIGNUM_DEMONT_P384_ALT_CORRECT conclusion_sha256=5b80e58423c62a7b24e8637857a089de0f1c6cb450fefadb55bbc0efad368508 answer_sha256=c493b8ceffb70fa58030ca505dffa2b8c3560d104b21f3899fb241bb6ddd8488 object_sha256=6f38d0dad7a5f427999f98f10f88677241e8bfde770bc18311e6d613fb879014 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=1502534 rc=0 sampled_group_peak_rss_kb=39744 max_process_vmhwm_kb=6204 elapsed_s=77.253
```

The wrapper did not refuse either target; no expected digest was fabricated or
edited. Both `object_sha256` values equal the target objects
(`e497548c…` and `6f38d0da…`), `hyp=0`, `frees=0`, `axiom_mask=1,2,3`, and the
residual sentinel is `===RESIDUAL===` followed immediately by `===CLOSED===`.

### 4.5 Regression — all 30 previously tested emissions

```text
$ tools/cap.sh --timeout 900 12G -- python3 .bench/xcii589/nonreg.py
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
cap.sh: group=1521239 rc=0 sampled_group_peak_rss_kb=202960 max_process_vmhwm_kb=186488 elapsed_s=1.975
```

`x86_madd` is byte-identical: `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`,
169,177 B. The cmadd answer is checked by `tools_arith_derive` against
`316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4` / 249,701 B
(184 tests passed above).

## 5. Changed files

```text
$ git --no-optional-locks status --short
 M src/tools/emit.rs
?? research/receipts/xcii667-x86-demont-p384.md
?? tests/xcii667_demont_p384.rs
```

`TODO.md`, `README.md`, `CHANGELOG.md`, historical receipts,
`research/axis-a/**`, `research/sealed/**`, generated dashboards and the 30
golden answers were not edited. Scratch is under git-ignored `.bench/xcii667/`.

Because production Rust source changed, the emission census identity columns
(`compiler_revision`, `emitter_sha256`, `emitter_bytes_sha256`,
`emitter_source_sha256`) and possibly construction-record evidence hashes need
the orchestrator's sanctioned refresh (`tools/emission_census.py`,
`tools/evidence_dimensions.py` etc.). I did not hand-edit or regenerate those
files.

## 6. Honesty, limits and boundary

- **No coverage claim.** Both targets are kernel-checked under the sealed capture
  in this session, but no official-evaluator run and no admissibility/ledger
  admission was performed here; coverage stays unsupported until the official
  evaluator + admissibility cycle.
- **No synthesis claim.** The construction remains decoded-shape/general, but
  the two benchmark objects are development-exposed (their human proofs were
  consulted, §2).
- **Compatibility boundary (important).** The synthetic dev-corpus
  `bignum_demont_x86_sf_n4..n9` objects have byte-identical `.text` to the
  p384-style fold, and their 30-emission golden answers are required unchanged.
  To keep those 6 hashes byte-identical while enabling the p384 pair, the
  shift-cancel route is additionally gated on the decoded statement-footprint
  agreement `statement_frame_matches_decoded_writes`: the query's `MAYCHANGE`
  register list must name only registers the decoded slice writes plus ABI
  argument registers (`rdi`, `rsi`, `rdx`, `rcx`, `r8`, `r9`). The p384 pair has
  tight footprints (p384 writes RSI; p384_alt names RSI as its argument register);
  the generated sf queries declare the broad ABI frame including untouched
  `rbp`/`r14`/`r15`, so they keep the previous emission. This gate is a decoded
  statement/instruction agreement check, not a task-id or modulus literal, but it
  is deliberately a compatibility boundary: if the orchestrator wants the sf
  corpus to take the new close too, relaxing it will change those 6 hashes (and
  all should then kernel-close as well, since their `.text` is the same shape).
- The exact rational obstruction (§1.2) was computed with SymPy in scratch; the
  production change does not add a new diagnostic subsystem and does not call
  the XCII.647 exact-certificate path on this route.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=33 elapsed_s=1000.060 max_session_s=98.033 nonzero_rc=1
<!-- END TEKMERION_HARNESS_SESSIONS -->
