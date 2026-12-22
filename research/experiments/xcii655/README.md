# XCII.655 — held-out mutation generality test for x86 `bignum_cmadd`

This directory holds the cmadd analogue of the XCII.464 / XCII.533 / XCII.534
`bignum_madd` mutation experiment.

## Files

- `experiment_xcii655_generate_cmadd_variants` (native; the Python prototypes
  `generate_cmadd_variants.py`, `run_sweep.py` and `test_generator.py` are
  retired in `research/rust-port-deletions.json`) — deterministic generator.
  Reuses the native ports of the XCII.464 generator machinery (conservative
  register/flag/memory model, `generate_reorders`, `generate_substitutions`)
  and the generic helpers (`assemble`, `decode_layout`, `classify_refusal`,
  `labels_and_targets`). It adds cmadd-specific role rewriting, layout
  derivation (`span = ret_stripped + 1`, `exit = ret_stripped - 1`),
  generated-query rewriting (only `(word pc,span)` and `pc + exit` change;
  entry `pc + 0x1` stays fixed), and cmadd emitter invocation.
- `experiment_xcii655_run_sweep` — sequential sealed-kernel sweep, one variant at a time,
  through `tools/cap.sh --timeout 900 12G -- tools/sealed_capture.sh ...`.
- `generator-manifest.json` — population, mutation metadata, source diffs,
  object/query/answer digests, emitter statuses.
- `variant-manifest.json` — per-variant kernel status, verdict fields, verdict
  object binding, admission class, transcript digests and pass rates.
- `receipt`: `research/receipts/xcii655-cmadd-heldout-mutations.md`.

## Inputs

- Source: `.bench/s2n-bignum/x86/generic/bignum_cmadd.S`
  (sha256 `01ac6659eab10b656c00859cd14ccd699d525aca3d06e7210913845973904abf`).
- Object: `.bench/s2n-bignum/x86/generic/bignum_cmadd.o`
  (sha256 `88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1`).
- Frozen query: `.bench/xcii522/cmadd.statement.txt`
  (sha256 `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8`).
  The original emitter also produces the identical answer from
  `.bench/xcii449/cmadd.query`; the generated-query path uses the statement
  file (with the same two layout tokens).
- Frozen engine: `research/sealed/frozen.json` pins
  `target/release/emit_x86` sha256
  `be426c57dc4e898d2e9d4cdebd5edcf3c6c4bf51b8fddaedcc723c11a08d3aea`,
  `target/release/emit` sha256
  `f76ed0e5c7bfaaa318f7cb128cfed3c34cf147cdb27767d6e78295a7935c8aef`, and
  `Cargo.lock` sha256
  `3ff8a775e2911a211f2e39cf8f3a24befbbe738c13d87c58c68fecf18a73062d`.
  The live files are verified against `frozen.json` before and after
  generation and before and after the kernel sweep; the engine is never
  rebuilt here.

## Held-out seeds

Fresh seeds, distinct from the madd dev seeds `{464, 4641, 4661}` and the
XCII.533/534 seeds `{5331, 5332, 5333, 5334}`:

| operator | seed | notes |
|---|---:|---|
| `register_permutation` | 6551 | exhaustive 5 non-identity permutations; seed orders the list |
| `schedule_reordering` | 6552 | `generate_reorders`, window 3, target 12 distinct objects |
| `instruction_substitution` | 6553 | `generate_substitutions`; all sound sites found (1) |

## Operators

1. **register_permutation** — free local roles `i=r10, h=r11, r=rbx` are
   permuted among `{r10, r11, rbx}` and the alias defines are updated
   consistently (`ishort`/`hshort` to `r10d`/`r11d`/`ebx`). Fixed ABI roles
   `p=rdi, z=rsi, c=r9, n=rcx, x=r8` are never touched. Only the role
   `#define` lines change; labels and branch targets are asserted unchanged.
   Expected population: all 5 non-identity permutations.
2. **schedule_reordering** — `asm_mutations.generate_reorders` on the
   cpp-preprocessed cmadd text with the conservative independence checker,
   window 3, a stream of 200 candidate schedules from seed 6552; consume until
   12 distinct sound objects are selected. Duplicate object digests (including
   the original object digest) are skipped and counted. Labels, branch targets
   and disassembly control-flow edges must match the original.
3. **instruction_substitution** — `asm_mutations.generate_substitutions` with
   its forward dead-flag guard. The cmadd source contains one guarded `xor`
   site (`xor r11, r11`, flags overwritten dead by the following `test`);
   the helper returns 1 sound substitution (`xor` to `mov r11, 0`).

## Emitter invocation

The sealed original and live tests invoke the frozen emitter with `--task`
(not `--theorem`/`--op`):

```
target/release/emit_x86 \
  --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
  --query <variant.query> --object <variant.object> \
  --mode answer --out <variant.answer>
```

The emitter only reads objects under `.bench/s2n-bignum`, so selected variant
objects are copied to `.bench/s2n-bignum/x86/generic/bignum_cmadd_xcii655_*.o`
(git-ignored). Scratch sources/queries/answers/logs stay under
`.bench/xcii655/**` (git-ignored).

## Re-running

```sh
cargo test --offline --test t11_131_7f_experiments_batch
target/debug/experiment_xcii655_generate_cmadd_variants
target/debug/experiment_xcii655_run_sweep
```

The generator refuses missing inputs and dies if the live frozen engine/lock
differs from `research/sealed/frozen.json`, if the original object/query/source
digests differ from the brief, or if the baseline answer differs from the
sealed original answer digest. Defaults write only to `.bench/xcii655/**` and
`research/experiments/xcii655/{generator,variant}-manifest.json`.

## Boundary

These are same-algorithm mutations of `bignum_cmadd` (register renaming,
independence-checked schedule reordering, dead-flag-guarded substitution), not
blind synthesis and not independent construction. A generated query changes
only the two layout numerals and is a specification-layout adaptation, not an
official benchmark pass@1 result. Kernel `status=checked` with `hyp=0`,
`frees=0`, `axiom_mask=1,2,3` bound to the variant object is a proof of the
variant object's own statement; the adjudicator's expected statement/object
bindings point at the original task, so `ConclusionMismatch`/`ObjectMismatch`
admission classes are identity refusals, not proof failures.
