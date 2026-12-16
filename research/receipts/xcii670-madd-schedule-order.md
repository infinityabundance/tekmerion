# XCII.670 — x86 `bignum_madd` schedule-order robustness close (T11.108.10)

Repository: `/mnt/1tb_kingston/Tekmerion`. Branch: `staging` at base commit
`4a1536b`. Date: 2026-12-16. No commit, push, tag or branch switch was
performed. `TODO.md`, `README.md`, `CHANGELOG.md`, historical receipts,
`research/sealed/**`, `research/axis-a/**` ledger cells and historical
experiment directories were not edited.

Every number below is derived from
`research/experiments/xcii670/variant-manifest.json`,
`research/experiments/xcii669/variant-manifest.json`,
`.bench/xcii670/emit_compare.json`, `.bench/xcii670/kernel_results.jsonl`,
`.bench/xcii670/*.log` or a verbatim command output quoted below.

## 0. Diagnosis and root cause

XCII.669 re-ran 47 schedule-reordering mutations of x86 `bignum_madd` and found
26 kernel-checked / 21 `TacticException` failures: 14 `Failure("dest_eq")`
(transferred 004, 006, 010, 024, 025, 028, 042, 043, 045, 046, 047; fresh 006,
016, 017) and 7 `Failure("hd")` (transferred 005, 009, 015, 023, 044, 048,
049). The emitted answer is a candidate followed by `PASS_CLOSE_TACTIC`
(`src/tools/arith_derive/pass_close.rs`). When the candidate closes all of its
own obligations, the appended closing sees one existential goal. When a
schedule variant leaves a residual candidate goal, the appended closing is
applied to every subgoal; on an `ensures` goal its `lhs (el 0 conjs)` raises
`Failure("dest_eq")`, and on a single zero-trip conservation equation its
`el 1 conjs` (`el` is `hd`-based in HOL Light) raises `Failure("hd")`. The
closing itself was not weakened or changed.

There were three decoded schedule shapes at the root cause, all term-spelling
mismatches downstream of instruction ordering:

1. **Branch zero-select ordering (`dest_eq` class).** When the guard's
   zero-select `cmovb` is scheduled strictly between the bound copy and the
   index copy (`branch_zero_order` true), the retained step equations reach the
   guard with the self-`xor` zero spelled `word_xor (read R15 s0) (read R15 s0)`
   while the emitted numeric face uses `word 0`. XCII.516 added the generic
   `WORD_XOR_REFL; VAL_WORD_0` normalisation in
   `normalise_self_xor_zero`, but gated it on
   `branch_zero_order && (reordered_outer || interleaved_epilogue)`. All 14
   `dest_eq` variants have `branch_zero_order` true but neither epilogue
   condition, so the normalisation was omitted. The branch obligation then left
   the unreduced `word_xor` inequality; the stepper failed with
   `Failure("tryfind")` at the next state and the candidate left `ensures`
   goals for the appended closing. (Scratch debug transcript
   `.bench/xcii670/debug_004e/verdict.transcript` printed
   `LEFT_TAKEN: ... word_xor (read R15 z0) (read R15 z0) ...` and
   `LEFT_TAUT: ... word_xor (read R15 s0) (read R15 s0) ...`, followed by
   `Stepping to state s13` and `Failure("tryfind")`.)
2. **Epilogue pointer-advance ordering (`hd` class).** In the canonical
   epilogue the two zero-`adc` shifts are followed by the two accumulator
   promotion copies and then the pointer advance (`add base,8`). In the seven
   `hd` failures (and several combined variants) the pointer advance is
   scheduled before a later promotion copy and before the loop-test compare.
   The zero-trip carrier then keeps the unreduced high word
   `word_add (word 0) (word (bitval ...))` instead of the canonical `bitval`
   parameter. The store-frame close's
   `MATCH_MP_TAC (ISPECL ... STORE_FRAME_CONSERVATION)` is an exact-conclusion
   match (all lemma variables instantiated), so it fails to match and the
   `TRY` around the close reverts, leaving the single zero-trip conservation
   equation; the appended closing then raises `Failure("hd")` on
   `el 1 conjs`. The existing `zero_carrier_rewrite` already re-derives the
   carrier with `REWRITE_TAC[...; WORD_XOR_REFL; VAL_WORD_0; WORD_ADD_0;
   VAL_WORD_BITVAL]` and the `2 EXP 64` numeral identity, but was gated on
   `reordered_outer && interleaved_shift_copy`, both false for these schedules.
   (Scratch transcript `.bench/xcii670/debug_005f/verdict.transcript` shows the
   residual `2 EXP 64 * val (word_add (word 0) (word (bitval ...)))`.)
3. **Delayed loop-head self-`xor` (variant 044 after fixes 1–2).** Variant 044
   schedules `mov rbp,rbx` before the loop-head `xor r15,r15`. With the zeroing
   self-`xor` no longer the first outer-head step, the keeping stepper retains
   `val (word_xor (read R15 s0) (read R15 s0))` in the inner-initial
   accumulator conjunct:
   `l0 + 2 EXP 64 * h0 + 2 EXP (2 * 64) * val (word_xor (read R15 s0) (read R15 s0)) = 2 EXP 64 * h0 + l0`.
   The inner-initial close's `REWRITE_TAC[MOD_0; VAL_WORD_0; MULT_CLAUSES; ...]
   THEN ARITH_TAC` did not reduce `word_xor x x`, so its `TRY` reverted and the
   initial goal became a residual for the appended closing (`dest_eq`). Scratch
   transcript `.bench/xcii670/debug_044.log` printed exactly that goal.

## 1. General decoded-shape change

Only `src/tools/emit.rs` was modified (353 lines changed: 335 insertions,
18 deletions). The change reuses the existing decoded-shape predicates,
`normalise_self_xor_zero`, and the existing zero-trip/initial rewrite strings;
no new diagnostic subsystem was added.

- **`epilogue_pointer_before_promotion`** (`src/tools/emit.rs:13224-13319`):
  decodes the unique base-only read-modify-write store
  (`add [base],value`), extracts the single general-register base from the
  store operand, locates the first control branch after the store and the
  compare that pairs with it (`arith_derive::compare_frame` verifies the pair),
  finds an immediate `add base, imm` pointer advance after the store, and
  requires that it follows at least one zero-`adc` carry shift and precedes a
  later pure register promotion copy, all before the loop-test compare. It
  returns false (fails closed) on ARM, missing store, non-single base, missing
  branch/compare, non-immediate advance, or missing shift/copy.
- **`delayed_prologue_zeroing_xor`** (`src/tools/emit.rs:13322-13354`): parses
  the decoded outer-head address, finds the last self-`xor` before the inner
  guard, and returns true exactly when that zeroing self-`xor` is not the first
  step at the outer head. Missing outer head or self-`xor` returns false (fails
  closed).
- **Branch normalisation gate** (`src/tools/emit.rs:21522-21524`):
  `zero_branch_normalisation` is now `padown_frame.is_some_and(|(branch,_)|
  branch_zero_order(steps, *branch))`; the unrelated
  `(reordered_outer || interleaved_epilogue)` conjunct was removed. The
  `WORD_XOR_REFL; VAL_WORD_0` normalisation is unchanged in
  `normalise_self_xor_zero`.
- **Epilogue carrier gate** (`src/tools/emit.rs:21525-21527` and
  `23305-23317`): `zero_carrier_rewrite` now fires for
  `(reordered_outer && interleaved_epilogue)` or
  `(epilogue_pointer_before_promotion && !interleaved_epilogue)`. The
  `!interleaved_epilogue` conjunct preserves the already-closing interleaved
  fresh schedules 007/019 byte-for-byte (both predicates are true there, but
  the old path already closes).
- **Initial self-`xor` rewrite** (`src/tools/emit.rs:21528-21530`,
  `22094-22125`): when `delayed_prologue_zeroing_xor` is true, the
  non-substituted inner-initial accumulator close emits `WORD_XOR_REFL;` ahead
  of its existing `MOD_0; VAL_WORD_0; MULT_CLAUSES; ...` rewrite; otherwise
  the exact previous text is emitted.

### Soundness and generality

- Every added tactic token is a generic HOL-word/num rewrite already used by
  the route (`WORD_XOR_REFL`, `VAL_WORD_0`, `WORD_ADD_0`, `VAL_WORD_BITVAL`,
  `ADD_CLAUSES`, `SUB_REFL`, and the definitional identity
  `18446744073709551616 = 2 EXP 64`). No kernel lemma, axiom, hypothesis,
  coefficient, statement or evidence table was changed; no proof was weakened.
- Both new predicates are decoded from the instruction stream and decoded
  control-flow pair only. They name no task id, variant index, literal schedule,
  routine name, register letter or step count. Every decode failure returns
  false, leaving the previous (observable residual) behaviour.
- The standard original answer is unchanged (`branch_zero_order` false,
  `epilogue_pointer_before_promotion` false, `delayed_prologue_zeroing_xor`
  false), and the 26 passing XCII.669 answers are unchanged
  (`emit_compare.json`: exactly the 21 previously failing variants changed).

## 2. Before/after totals

| scope | before | after (this session) |
| --- | ---: | ---: |
| XCII.669 schedule variants emitted | 47/47 | 47/47 (21 answers changed, 26 byte-identical) |
| XCII.669 previously failing variants kernel-checked | 0/21 | **21/21 checked, closed, object-bound** |
| XCII.669 previously passing variants re-kernel-checked | — | **10/26 checked, closed, object-bound** (4 transferred + 6 fresh; remaining 16 answers byte-identical, not re-run) |
| Original x86 `bignum_madd` | checked, 169177 B | **byte-identical, kernel checked rc=0** |
| Original x86 `bignum_cmadd` | checked, 249701 B | **byte-identical, kernel checked rc=0** |
| 30-emission baseline nonreg | 30 MATCH | **30 MATCH, diff=0** |

The 31 re-run variants are recorded in
`research/experiments/xcii670/variant-manifest.json`; full logs are under
`.bench/xcii670/kernel_*.log`.

## 3. Commands and verbatim key outputs

All builds, tests, emissions and kernel sessions ran under `tools/cap.sh` with
a 12 GB cap and
`TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii670/sessions.jsonl`;
kernel sessions were strictly sequential, one at a time, `-j1` where relevant,
with absolute `--workdir`, statement, object and answer paths.

### 3.1 Release build and original byte identity

```
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii670/sessions.jsonl \
    tools/cap.sh --timeout 3600 12G -- cargo build --release --offline
    Finished `release` profile [optimized] target(s) in 1m 25s
cap.sh: group=2123775 rc=0 sampled_group_peak_rss_kb=2776460 max_process_vmhwm_kb=2151092 elapsed_s=85.390
```

Original emission:

```
$ target/release/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT \
    --query .bench/xcii339/x86madd/query.txt \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --mode answer --out .bench/xcii670/orig/madd.answer
wrote /mnt/1tb_kingston/Tekmerion/.bench/xcii670/orig/madd.answer mode=answer task=x86.bignum_madd.BIGNUM_MADD_CORRECT entry=0 last=50 neg=false accumulate=[] bytes=169177
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  .bench/xcii670/orig/madd.answer
169177 .bench/xcii670/orig/madd.answer

$ target/release/emit_x86 --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
    --query .bench/xcii522/cmadd.statement.txt \
    --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --mode answer --out .bench/xcii670/orig/cmadd.answer
wrote /mnt/1tb_kingston/Tekmerion/.bench/xcii670/orig/cmadd.answer mode=answer task=x86.bignum_cmadd.BIGNUM_CMADD_CORRECT entry=0 last=41 neg=false accumulate=[] bytes=249701
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/xcii670/orig/cmadd.answer
249701 .bench/xcii670/orig/cmadd.answer
```

Sealed kernel checks of the original answers:

```
$ tools/cap.sh --timeout 900 12G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement /mnt/1tb_kingston/Tekmerion/.bench/xcii339/x86madd/query.txt \
    --library-dir .bench/xcii34/gen \
    --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/generic/bignum_madd.o \
    --answer /mnt/1tb_kingston/Tekmerion/.bench/xcii670/orig/madd.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 900 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii670/sealed_original_madd
rc=0
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
sealed: CHECKED: kernel rc=0, adjudicator rc=0

$ tools/cap.sh --timeout 900 12G -- tools/sealed_capture.sh \
    --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --arch x86 \
    --statement /mnt/1tb_kingston/Tekmerion/.bench/xcii522/cmadd.statement.txt \
    --library-dir .bench/xcii34/gen \
    --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --answer /mnt/1tb_kingston/Tekmerion/.bench/xcii670/orig/cmadd.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 900 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii670/sealed_original_cmadd
rc=0
===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1
===RESIDUAL===
===CLOSED===
sealed: CHECKED: kernel rc=0, adjudicator rc=0
```

### 3.2 Emission of the 47 XCII.669 variants

Each variant was emitted once with the rebuilt release emitter using the
manifest's absolute query/object paths and a new answer under
`.bench/xcii670/answers/<part>_<idx>.answer`
(`target/release/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT
--query <variant.query> --object <variant.object> --mode answer --out <new
answer>`). Verbatim comparison result:

```
changed count 21 of 47
changed tags: ['transferred_004', 'transferred_005', 'transferred_006',
 'transferred_009', 'transferred_010', 'transferred_015', 'transferred_023',
 'transferred_024', 'transferred_025', 'transferred_028', 'transferred_042',
 'transferred_043', 'transferred_044', 'transferred_045', 'transferred_046',
 'transferred_047', 'transferred_048', 'transferred_049', 'fresh_006',
 'fresh_016', 'fresh_017']
```

### 3.3 Kernel re-runs

Command shape for each of the 31 re-run variants (sequential; wrapper rc=5 is
the expected `ObjectMismatch` identity refusal because the adjudicator expects
the original object; the kernel status is `checked` and binds to the variant
object):

```
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii670/sessions.jsonl \
  tools/cap.sh --timeout 900 12G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement <abs variant.query> --library-dir .bench/xcii34/gen \
    --object <abs variant.object> \
    --answer /mnt/1tb_kingston/Tekmerion/.bench/xcii670/answers/<tag>.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 900 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii670/sealed_<tag>
```

Every run produced `===RESIDUAL===` immediately followed by `===CLOSED===`
(no residual text), `===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT
conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f
hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=<variant object>` and no tactic
exception. Per-variant summary (full object and verdict lines are in
`research/experiments/xcii670/variant-manifest.json`; all `object_bound=true`):

| variant | before (XCII.669) | after | residual | object bound | answer sha12 |
| --- | --- | --- | --- | --- | --- |
| fresh_000 | checked | checked | `===CLOSED===` | true | 13ceb9020acd |
| fresh_002 | checked | checked | `===CLOSED===` | true | 7139899c1639 |
| fresh_005 | checked | checked | `===CLOSED===` | true | 7139899c1639 |
| fresh_006 | `Failure("dest_eq")` | checked | `===CLOSED===` | true | 6ba0584db8c4 |
| fresh_007 | checked | checked | `===CLOSED===` | true | ace4b3037631 |
| fresh_008 | checked | checked | `===CLOSED===` | true | ace4b3037631 |
| fresh_015 | checked | checked | `===CLOSED===` | true | 0d4fe663c902 |
| fresh_016 | `Failure("dest_eq")` | checked | `===CLOSED===` | true | 6ba0584db8c4 |
| fresh_017 | `Failure("dest_eq")` | checked | `===CLOSED===` | true | 6ba0584db8c4 |
| fresh_018 | checked | checked | `===CLOSED===` | true | 7139899c1639 |
| fresh_019 | checked | checked | `===CLOSED===` | true | ace4b3037631 |
| transferred_001 | checked | checked | `===CLOSED===` | true | ac6c4c0ed89f |
| transferred_003 | checked | checked | `===CLOSED===` | true | ac6c4c0ed89f |
| transferred_004 | `Failure("dest_eq")` | checked | `===CLOSED===` | true | 6ba0584db8c4 |
| transferred_005 | `Failure("hd")` | checked | `===CLOSED===` | true | f757de365836 |
| transferred_006 | `Failure("dest_eq")` | checked | `===CLOSED===` | true | 6ba0584db8c4 |
| transferred_009 | `Failure("hd")` | checked | `===CLOSED===` | true | f757de365836 |
| transferred_010 | `Failure("dest_eq")` | checked | `===CLOSED===` | true | 6ba0584db8c4 |
| transferred_015 | `Failure("hd")` | checked | `===CLOSED===` | true | f757de365836 |
| transferred_023 | `Failure("hd")` | checked | `===CLOSED===` | true | f757de365836 |
| transferred_024 | `Failure("dest_eq")` | checked | `===CLOSED===` | true | 7a9307409fcf |
| transferred_025 | `Failure("dest_eq")` | checked | `===CLOSED===` | true | 7a9307409fcf |
| transferred_028 | `Failure("dest_eq")` | checked | `===CLOSED===` | true | 7a9307409fcf |
| transferred_042 | `Failure("dest_eq")` | checked | `===CLOSED===` | true | 7a9307409fcf |
| transferred_043 | `Failure("dest_eq")` | checked | `===CLOSED===` | true | 7a9307409fcf |
| transferred_044 | `Failure("hd")` | checked | `===CLOSED===` | true | b6648df093c4 |
| transferred_045 | `Failure("dest_eq")` | checked | `===CLOSED===` | true | 7a9307409fcf |
| transferred_046 | `Failure("dest_eq")` | checked | `===CLOSED===` | true | 7a9307409fcf |
| transferred_047 | `Failure("dest_eq")` | checked | `===CLOSED===` | true | 7a9307409fcf |
| transferred_048 | `Failure("hd")` | checked | `===CLOSED===` | true | f757de365836 |
| transferred_049 | `Failure("hd")` | checked | `===CLOSED===` | true | f757de365836 |

### 3.4 Deliberate answer changes (mutated variants only)

All 21 changed answers are previously failing mutated variants; all 26 passing
variants and the original are unchanged. Old digest is the shared standard
`ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`
(169177 B) for every row:

| variant | old sha256 / bytes | new sha256 / bytes |
| --- | --- | --- |
| transferred 4 | `ac6c4c…b9ca927` / 169177 | `6ba0584db8c46e0d83a22ff68b583f846be0b6aa6bcf70298bf679bc7b2c507f` / 169227 |
| transferred 5 | `ac6c4c…b9ca927` / 169177 | `f757de3658360af489e09b26a32ac9fe8594b47d23b63c6f5acaecf2cdf88dda` / 169357 |
| transferred 6 | `ac6c4c…b9ca927` / 169177 | `6ba0584db8c46e0d83a22ff68b583f846be0b6aa6bcf70298bf679bc7b2c507f` / 169227 |
| transferred 9 | `ac6c4c…b9ca927` / 169177 | `f757de3658360af489e09b26a32ac9fe8594b47d23b63c6f5acaecf2cdf88dda` / 169357 |
| transferred 10 | `ac6c4c…b9ca927` / 169177 | `6ba0584db8c46e0d83a22ff68b583f846be0b6aa6bcf70298bf679bc7b2c507f` / 169227 |
| transferred 15 | `ac6c4c…b9ca927` / 169177 | `f757de3658360af489e09b26a32ac9fe8594b47d23b63c6f5acaecf2cdf88dda` / 169357 |
| transferred 23 | `ac6c4c…b9ca927` / 169177 | `f757de3658360af489e09b26a32ac9fe8594b47d23b63c6f5acaecf2cdf88dda` / 169357 |
| transferred 24 | `ac6c4c…b9ca927` / 169177 | `7a9307409fcf61463818e90e593de1cfd66d411ec072539cb42c0c47a26448ac` / 169407 |
| transferred 25 | `ac6c4c…b9ca927` / 169177 | `7a9307409fcf61463818e90e593de1cfd66d411ec072539cb42c0c47a26448ac` / 169407 |
| transferred 28 | `ac6c4c…b9ca927` / 169177 | `7a9307409fcf61463818e90e593de1cfd66d411ec072539cb42c0c47a26448ac` / 169407 |
| transferred 42 | `ac6c4c…b9ca927` / 169177 | `7a9307409fcf61463818e90e593de1cfd66d411ec072539cb42c0c47a26448ac` / 169407 |
| transferred 43 | `ac6c4c…b9ca927` / 169177 | `7a9307409fcf61463818e90e593de1cfd66d411ec072539cb42c0c47a26448ac` / 169407 |
| transferred 44 | `ac6c4c…b9ca927` / 169177 | `b6648df093c4d0fb4f54fe8ca1dd5c10e1b66c7d36962ea0fedd81fb9b2a7348` / 169422 |
| transferred 45 | `ac6c4c…b9ca927` / 169177 | `7a9307409fcf61463818e90e593de1cfd66d411ec072539cb42c0c47a26448ac` / 169407 |
| transferred 46 | `ac6c4c…b9ca927` / 169177 | `7a9307409fcf61463818e90e593de1cfd66d411ec072539cb42c0c47a26448ac` / 169407 |
| transferred 47 | `ac6c4c…b9ca927` / 169177 | `7a9307409fcf61463818e90e593de1cfd66d411ec072539cb42c0c47a26448ac` / 169407 |
| transferred 48 | `ac6c4c…b9ca927` / 169177 | `f757de3658360af489e09b26a32ac9fe8594b47d23b63c6f5acaecf2cdf88dda` / 169357 |
| transferred 49 | `ac6c4c…b9ca927` / 169177 | `f757de3658360af489e09b26a32ac9fe8594b47d23b63c6f5acaecf2cdf88dda` / 169357 |
| fresh 6 | `ac6c4c…b9ca927` / 169177 | `6ba0584db8c46e0d83a22ff68b583f846be0b6aa6bcf70298bf679bc7b2c507f` / 169227 |
| fresh 16 | `ac6c4c…b9ca927` / 169177 | `6ba0584db8c46e0d83a22ff68b583f846be0b6aa6bcf70298bf679bc7b2c507f` / 169227 |
| fresh 17 | `ac6c4c…b9ca927` / 169177 | `6ba0584db8c46e0d83a22ff68b583f846be0b6aa6bcf70298bf679bc7b2c507f` / 169227 |

## 4. Regression nonreg — all 30 baseline emissions

`.bench/xcii670/nonreg.py` is a copy of `.bench/xcii589/nonreg.py` writing
under `.bench/xcii670/nonreg` and invoking the rebuilt release binaries
(`target/release/emit`, `target/release/emit_x86`):

```
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii670/sessions.jsonl \
    tools/cap.sh --timeout 900 12G -- python3 .bench/xcii670/nonreg.py
name rc sha bytes MATCH
x86_madd                     rc=0 ac6c4c0ed89f6988 169177 want=ac6c4c0ed89f6988 MATCH
arm_demont_p256              rc=0 f9e95c242bebbfd6   1681 want=f9e95c242bebbfd6 MATCH
arm_demont_p256k1            rc=0 0dd3a8169b99fd28   5686 want=0dd3a8169b99fd28 MATCH
arm_demont_sm2               rc=0 43e574f701658515   1680 want=43e574f701658515 MATCH
arm_demont_p521              rc=0 eb8d0c4e6abca7f4   6614 want=eb8d0c4e6abca7f4 MATCH
x86_p256_alt                 rc=0 bd4904baaff7ae9d   2054 want=bd4904baaff7ae9d MATCH
... (all 18 x86_corpus_{lg,adx,sf}_n4..n9 and 6 arm_corpus_demont_n4..n9 rows MATCH) ...
total=30 diff=0
cap.sh: group=2491968 rc=0 sampled_group_peak_rss_kb=205044 max_process_vmhwm_kb=184652 elapsed_s=1.745
```

## 5. Tests and clippy

All commands used `tools/cap.sh`, 12 GB, with the absolute ledger; sequential.

```
$ tools/cap.sh --timeout 1200 12G -- cargo test --offline --test tools_emit
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.30s
cap.sh: group=2586676 rc=0 sampled_group_peak_rss_kb=8405424 max_process_vmhwm_kb=5381916 elapsed_s=107.507

$ tools/cap.sh --timeout 1200 12G -- cargo test --offline --test tools_arith_derive
test result: ok. 184 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.28s
cap.sh: group=2591796 rc=0 sampled_group_peak_rss_kb=446724 max_process_vmhwm_kb=418760 elapsed_s=9.615

$ tools/cap.sh --timeout 1200 12G -- cargo test --offline --lib tools::emit
test result: ok. 260 passed; 0 failed; 0 ignored; 0 measured; 787 filtered out; finished in 0.52s
cap.sh: group=2592386 rc=0 sampled_group_peak_rss_kb=4390040 max_process_vmhwm_kb=4662648 elapsed_s=78.049

$ tools/cap.sh --timeout 1200 12G -- cargo test --offline --lib arith
test result: ok. 386 passed; 0 failed; 0 ignored; 0 measured; 661 filtered out; finished in 2.02s
cap.sh: group=2594522 rc=0 sampled_group_peak_rss_kb=43760 max_process_vmhwm_kb=26124 elapsed_s=2.133

$ tools/cap.sh --timeout 1200 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.43s
cap.sh: group=2595059 rc=0 sampled_group_peak_rss_kb=2240316 max_process_vmhwm_kb=1105616 elapsed_s=4.498
```

New tests cover the added decoded predicates and their fail-closed cases:
`xcii515_zero_trip_carrier_tests` (pointer advance P1/P2 detected; canonical
order, post-test copy, interleaved shift excluded; ARM/missing compare/
non-immediate advance refused; interleaved-shape dual-predicate behaviour) and
`xcii516_zero_branch_order_tests` (delayed zeroing self-`xor` detected;
leading self-`xor`, missing self-`xor`/head refused).

### 5.1 `hand_choices.py` and construction-record check

```
$ python3 tools/hand_choices.py
...
TOTAL: 5 hand choice(s) across 4 record(s) (5 routine-specific hand-authored texts + 0 still hand-supplied historical items; 29 derived, 5 no longer needed; historical 23 premises + 11 terminal-stitch facts)
```

The count remains **5** (x86 madd 1 `PASS_CLOSE_TACTIC`; x86 cmadd 4), no new
hand-authored text was introduced.

```
$ python3 tools/evidence_dimensions.py --check-construction-record \
    research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json
  emitter_reproduces yes
  answer_binding differs=true binds=sealed_verdict_answer_sha256
  hand_choices_count 1
admitted 1

$ python3 tools/evidence_dimensions.py --check-construction-record \
    research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json
  emitter_reproduces yes
  answer_binding differs=false binds=sealed_verdict_answer_sha256
  hand_choices_count 4
admitted 1
```

**Stale source line references (reported, not hand-edited):**

- x86 madd construction record `emit_condition`
  `src/tools/emit.rs:34360-34367 (Conclusion::VariableArith { form:
  VarArith::Madd, .. })`: already stale at base `4a1536b` (that range is
  inside the p521 template); the analogous live append gate
  (`append_to_assembled_answer` under the variable-arith madd conclusion) is
  currently around `src/tools/emit.rs:39509-39522`, with the parsed-shape match
  at `28148-28158`.
- x86 cmadd construction record refs `src/tools/emit.rs:27844-27846` now map
  to `28161-28163`, and `39174-39180` now map to `39491-39497` (uniform
  +317-line shift from this edit).
- All construction-record **evidence file hashes** still match current files
  (checked for both madd and cmadd: all `ok`, none stale). No ledger cells or
  construction records were edited.

## 6. Resource record

Before (session start):

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          82          30           1          12          42
Swap:            125         107          18
$ df -h /mnt/1tb_kingston
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.1T  147G  89% /mnt/1tb_kingston
```

After (all kernel sessions, tests and clippy completed):

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125         100          22           0           4          25
Swap:            125         125           0
$ df -h /mnt/1tb_kingston
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.1T  145G  89% /mnt/1tb_kingston
```

Available RAM was 42 GB before (above the 3 × 12 GB = 36 GB gate) and 25 GB
after; all long kernel/test runs were completed before this final-after check,
and no additional long run was started at 25 GB available. Project-volume free
space was 147G before and 145G after, above the 3 GB gate. No cap fired; the
largest sampled group RSS was 8,405,424 KB in `tools_emit` (below the 12 GB
cap), and each kernel session sampled about 0.5 GB or less.

## 7. Changed files and artifacts

- `src/tools/emit.rs` — modified (335 insertions, 18 deletions); new decoded
  predicates + tests + gated rewrites as described in §1.
- `research/experiments/xcii670/variant-manifest.json` — new commit-ready
  manifest of the emission comparison, 31 kernel re-runs, original checks,
  nonreg summary and test counts.
- `research/receipts/xcii670-madd-schedule-order.md` — this receipt.
- Git-ignored scratch under `.bench/xcii670/` (answers, logs, sealed workdirs,
  `emit_compare.json`, `kernel_results.jsonl`, `nonreg.py`, `nonreg.out`,
  debug transcripts, `sessions.jsonl`).
- No `.ml` helper, test source, frozen file, ledger cell or historical receipt
  was modified.

`git status --short` at the end:

```
 M src/tools/emit.rs
?? research/experiments/xcii670/
?? research/receipts/xcii670-madd-schedule-order.md
```

## 8. Honesty, limits and boundary

- This is **development-exposed mutation robustness only**: the 21 repaired
  variants are schedule-reordering mutations of one shipped x86 `bignum_madd`
  routine from XCII.464/XCII.669; the fresh-seed variants were already exposed
  by XCII.669. No coverage, blind-synthesis or independent-construction claim
  is made.
- Of the 26 previously passing XCII.669 variants, 10 were freshly re-checked in
  the kernel and 16 were not re-run; their answers are byte-identical to the
  XCII.669 checked answers, but this receipt does not claim a fresh verdict for
  those 16.
- Verdicts bind to the variant object via `object_sha256` equality
  (`object_bound=true` for all 31 re-runs and both originals); answer digest
  equality was never used as a substitute for a verdict.
- `research/sealed/frozen.json` was **not** modified (out of the allowed write
  set). The rebuilt release `target/release/emit_x86` has sha256
  `03b9d10944e2147f328b7b9617ad0a6fbdbcb9826d6992d25af2b16efc6f6446`
  (source `src/tools/emit.rs` sha256
  `a6a3de87617ce92a760ad4f45d1ff824563266e7a85186e72bc992bc0c8b83f2`), so the
  frozen-engine pin and any construction-record line-ref refresh are left for
  the orchestrator's sanctioned refresh.
- The wrapper `rc=5` on variant re-runs is the expected `ObjectMismatch`
  identity refusal; the reported kernel verdict is `status=checked` with
  `hyp=0`, `frees=0`, `axiom_mask=1,2,3` and an immediate `===CLOSED===`.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=195 elapsed_s=11403.049 max_session_s=135.357 nonzero_rc=51
<!-- END TEKMERION_HARNESS_SESSIONS -->
