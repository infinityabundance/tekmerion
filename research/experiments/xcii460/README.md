# XCII.460 — reproducible same-shape `bignum_madd` sibling (variant B)

This directory holds the **tracked, reproducible** form of the T11.77.20 sibling test
that was first run under the git-ignored `.bench/xcii460/`. It rebuilds one
register-renamed x86 `bignum_madd` variant and checks its semantics against the
sealed original object. No binary, answer, transcript, or bench artifact is
committed here.

## Provenance

- **Original implementation source:** `.bench/s2n-bignum/x86/generic/bignum_madd.S`.
  This is the benchmark's allowed **implementation source**, not a proof. No
  `proofs/*.ml` file is referenced or read.
- **Frozen statement:** `.bench/xcii339/x86madd/query.txt`,
  sha256 `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` (970 B).
  It is byte-identical to the `x86.bignum_madd.BIGNUM_MADD_CORRECT.query` field of
  `.bench/problems.json`.
- **Original object compared against:** `.bench/s2n-bignum/x86/generic/bignum_madd.o`,
  sha256 `2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80`
  (the sealed original; never modified).
- **Unmodified close:** `src/tools/arith_derive/pass_close.rs`
  (`PASS_CLOSE_TACTIC`), sha256
  `27ffd799febab34826874b6f5cfecb294f1dd37a62b46f785ad77ec28a651272`, identical to
  `HEAD`. It is not changed by this experiment.
- **The `.o` is rebuilt locally and is not committed.** The tracked source is
  rebuildable; the build output goes under the git-ignored
  `.bench/xcii460/repro/`.

## Role map (variant B)

Only the eight role `#define`s differ from the original. `c/h/l` keep their
original registers so the emitted exit-stability template runs unchanged; the
five non-accumulator roles are renamed.

| role | original | variant B |
| --- | --- | --- |
| `c` | `r15` | `r15` (unchanged) |
| `h` | `r14` | `r14` (unchanged) |
| `l` | `r13` | `r13` (unchanged) |
| `x` | `r12` | `rbp` |
| `y` | `r11` | `r12` |
| `i` | `rbx` | `r10` |
| `k` | `r10` | `r11` |
| `m` | `rbp` | `rbx` |

`rax`/`rdx` remain the `mul` operands; `rdi/rsi/rcx/r8/r9` keep their ABI
roles. Instruction order and every encoding length are unchanged, so the
trimmed offsets are identical to the sealed object (`outer_head 0x1e`,
`outer_test 0x7c`, `inner_head 0x4c`, `inner_test 0x65`, `ret 0x8e`).

Expected variant object:

```
0d0f2e9dbc752c57955c8c04028b18feac9117cbc58012ff1fe8c9a518153332  bignum_madd_variantB.o   (1456 B)
```

## Files

- `bignum_madd_variantB.S` — the exact variant-B source (original license header,
  original instruction body, only the role `#define` block changed).
- `madd_harness.c` — the exact semantic harness used for T11.77.20. It links the
  original object (`bignum_madd`) and a symbol-renamed copy of the variant
  (`bignum_madd_variant`), calls both on identical inputs, and independently
  computes `a*b + c` with 128-bit schoolbook arithmetic.
- `build.sh` — rebuilds the variant object with the s2n-bignum rule, checks the
  digest, builds and runs the harness. It refuses (exit 2) if the source tree or
  the required tools are absent; it never fetches anything.
- `README.md` — this file.

## Reproduce (build + semantics)

From the repository root:

```sh
tools/cap.sh 8G -- sh -c '/usr/bin/gcc -E -I.bench/s2n-bignum/include research/experiments/xcii460/bignum_madd_variantB.S | /usr/bin/as -o .bench/xcii460/repro/bignum_madd_variantB.o -'
```

This is the s2n-bignum rule (`$(CC) -E -I../../include $< | as -o $@ -`). The
object digest must be `0d0f2e9d…`:

```sh
sha256sum .bench/xcii460/repro/bignum_madd_variantB.o
```

Then the harness:

```sh
/usr/bin/objcopy --redefine-sym bignum_madd=bignum_madd_variant \
    .bench/xcii460/repro/bignum_madd_variantB.o \
    .bench/xcii460/repro/bignum_madd_variantB_renamed.o
tools/cap.sh 8G -- /usr/bin/gcc -O2 -Wall -Wextra \
    -o .bench/xcii460/repro/madd_harness \
    research/experiments/xcii460/madd_harness.c \
    .bench/s2n-bignum/x86/generic/bignum_madd.o \
    .bench/xcii460/repro/bignum_madd_variantB_renamed.o
tools/cap.sh 8G -- .bench/xcii460/repro/madd_harness
```

Expected:

```
cases=1455 failures=0
SEMANTICS_PASS
```

Or simply:

```sh
tools/cap.sh 8G -- research/experiments/xcii460/build.sh
```

(`build.sh` performs the same steps and additionally refuses if either object
digest differs from the expected value.)

## Reproduce the emitted answer (optional)

The emitter authorises input objects only under `.bench/s2n-bignum`, so copy the
rebuilt object there first (this is a new file; the original is untouched):

```sh
cp .bench/xcii460/repro/bignum_madd_variantB.o \
   .bench/s2n-bignum/x86/generic/bignum_madd_variantB.o
tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_variantB.o \
    --query .bench/xcii339/x86madd/query.txt \
    --theorem BIGNUM_MADD_CORRECT --op madd --mode answer \
    --out .bench/xcii460/bignum_madd_variantB.answer
sha256sum .bench/xcii460/bignum_madd_variantB.answer
wc -c      .bench/xcii460/bignum_madd_variantB.answer
```

Expected answer:

```
e9539e5adef2255d708d8b4a6797f233ca8b76a4d35d258acde708e18cd0dc17  bignum_madd_variantB.answer
169177
```

## Sealed verdict (for reference)

The sealed command is the existing path; it consumes the variant object and the
emitted answer, and pins the expected original artifact digest from
`research/axis-a/artifact-bindings.csv`.

```sh
tools/cap.sh --timeout 2400 12G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii339/x86madd/query.txt --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_variantB.o \
    --answer .bench/xcii460/bignum_madd_variantB.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii460/sealedB
```

Expected decisive lines:

```
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=0d0f2e9dbc752c57955c8c04028b18feac9117cbc58012ff1fe8c9a518153332
Rejection: ObjectMismatch { expected: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80", found: "0d0f2e9dbc752c57955c8c04028b18feac9117cbc58012ff1fe8c9a518153332" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

The kernel checks the frozen statement for the variant (`status=checked`,
`hyp=0`, `frees=0`, `mask=[1,2,3]`, the same conclusion `00dd0e49…`). The sealed
**admission** refuses only because the artifact binding pins the original object
digest; that is a provenance gate, not a close dependency.

## Notes

- This directory tracks only variant B (the carry-preserving sibling, which
  exercises the close). The more aggressive variant A (all eight roles renamed,
  including `c/h/l`) is documented in
  `research/receipts/xcii460-sibling-transfer.md`: its answer is emitted but the
  candidate's exit-stability renderer fails first
  (`EXIT_CONSERVATION_UNCLOSED: post-store conservation`, then `Failure("hd")`),
  before `PASS_CLOSE_TACTIC` is entered.
- This is a **generality test**, not an independent synthesis: the proof text is
  emitted by the unmodified engine; only the implementation object is
  independently built.
- No network access is used. If `.bench/s2n-bignum` or the frozen inputs are
  absent, the build refuses; it never fetches anything.
