# XCII.664 — fresh-seed held-out cmadd mutation evaluation under the updated engine

This directory holds the fresh-seed out-of-sample follow-up to XCII.655 for
x86 `bignum_cmadd`. It runs under the engine frozen after the XCII.661–663
register-role, span-bound and order-sensitivity fixes, generates a genuinely new
schedule-reordering population (new seed, deduplicated against every object
digest in the XCII.655 manifest), emits once per variant and kernel-checks each
emitted answer sequentially.

## Files

- `generate_cmadd_variants.py` — deterministic generator adapted from
  `research/experiments/xcii655/generate_cmadd_variants.py` (the XCII.655 copy is
  untouched). It reuses `research/experiments/xcii464/asm_mutations.py` and the
  generic helpers from `research/experiments/xcii464/generate_variants.py`
  (`assemble`, `decode_layout`, `classify_refusal`, `labels_and_targets`).
  Additions over XCII.655: fresh seeds, output paths under `.bench/xcii664/**`,
  and mandatory object-digest deduplication against the original object **and
  every object digest in `research/experiments/xcii655/generator-manifest.json`**.
- `run_sweep.py` — sequential sealed-kernel sweep, one variant at a time,
  through `tools/cap.sh --timeout 900 12G -- tools/sealed_capture.sh ...` with
  absolute statement/object/answer paths and an absolute `--workdir`.
- `test_generator.py` — unit tests for the generator helpers, fresh seeds,
  prior-manifest dedupe loading and the exhaustive control counts.
- `sweep-freeze.json` — pre-run engine freeze record (base commit `82b220f`,
  release binary digests, `Cargo.lock` and `frozen.json` digests, artifact
  blobs, timestamp).
- `generator-manifest.json` — population, mutation metadata, source diffs,
  dedupe record, object/query/answer digests, emitter statuses.
- `variant-manifest.json` — per-variant kernel status, verdict fields, verdict
  object binding, admission class, transcript digests and pass rates.
- `receipt`: `research/receipts/xcii664-cmadd-fresh-seed.md`.

## Inputs

- Source: `.bench/s2n-bignum/x86/generic/bignum_cmadd.S`
  (sha256 `01ac6659eab10b656c00859cd14ccd699d525aca3d06e7210913845973904abf`).
- Object: `.bench/s2n-bignum/x86/generic/bignum_cmadd.o`
  (sha256 `88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1`).
- Frozen query: `.bench/xcii522/cmadd.statement.txt`
  (sha256 `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8`).
- Prior population manifest: `research/experiments/xcii655/generator-manifest.json`
  (sha256 `7b6f076ebbc53c45893f02f2aa2574fe19b7a0b7b210d3441f5ae0a8ddc2b941`),
  whose 18 selected object digests seed the dedupe set.
- Frozen engine: `research/sealed/frozen.json` pins
  `target/release/emit` sha256
  `9dc24b3080e23e1ba495324284727002aad4a2c551950b740f0c493c72eb3082` (6,035,680 B),
  `target/release/emit_x86` sha256
  `358f5c764b2e410db9fa5d7d0e010d072ab3d74aebd44b1886d29bf3db324864` (6,129,200 B),
  and `Cargo.lock` sha256
  `259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d`. The live
  files are verified against `frozen.json` before and after generation and
  before and after the kernel sweep; the engine is never rebuilt inside the
  experiment.

## Fresh seeds

Distinct from madd dev seeds `{464, 4641, 4661}`, XCII.533/534 seeds
`{5331, 5332, 5333, 5334}`, and XCII.655 cmadd seeds `{6551, 6552, 6553}`:

| operator | seed | notes |
|---|---:|---|
| `register_permutation` | 6641 | exhaustive 5 non-identity permutations (control) |
| `schedule_reordering` | 6642 | `generate_reorders`, window 3, target 12 distinct objects |
| `instruction_substitution` | 6643 | exhaustive sound substitution set (control) |

## Operators and dedupe

1. **register_permutation** — exhaustive for this source (the 5 non-identity
   permutations of free roles `i=r10, h=r11, r=rbx` over `{r10, r11, rbx}`).
   Each object is expected to repeat an XCII.655 object, so all 5 are skipped
   and counted as duplicates; none is emitted as new.
2. **schedule_reordering** — `asm_mutations.generate_reorders` on the
   cpp-preprocessed cmadd text with the conservative independence checker,
   window 3, 200 candidates from seed 6642, consuming until 12 distinct sound
   objects not in the original object or the 18 XCII.655 digests are selected.
   Labels, branch targets and disassembly control-flow edges must match the
   original.
3. **instruction_substitution** — exhaustive for this source (the helper finds
   one dead-flag-guarded `xor r11, r11` site). Its single object repeats an
   XCII.655 object and is skipped/counted as a duplicate.

## Emitter invocation

```
target/release/emit_x86 \
  --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
  --query <variant.query> --object <variant.object> \
  --mode answer --out <variant.answer>
```

Variant objects are staged under
`.bench/s2n-bignum/x86/generic/bignum_cmadd_xcii664_*.o` (git-ignored) because
the emitter only reads objects under `.bench/s2n-bignum`. Scratch
sources/queries/answers/logs stay under `.bench/xcii664/**` (git-ignored).

## Re-running

```
python3 research/experiments/xcii664/test_generator.py
python3 research/experiments/xcii664/generate_cmadd_variants.py
python3 research/experiments/xcii664/run_sweep.py
```

The generator refuses missing inputs, dies if the live frozen engine/lock
differs from `research/sealed/frozen.json`, if the original object/query/source
digests differ from the brief, if the prior XCII.655 manifest is missing, or if
the baseline answer differs from the sealed original answer digest. Defaults
write only to `.bench/xcii664/**` and
`research/experiments/xcii664/{generator,variant}-manifest.json`.

## Boundary

These are same-algorithm mutations of `bignum_cmadd` (independence-checked
schedule reordering; exhaustive register/substitution controls), not blind
synthesis and not independent construction. A generated query changes only the
two layout numerals and is a specification-layout adaptation, not an official
benchmark pass@1 result. Kernel `status=checked` with `hyp=0`, `frees=0`,
`axiom_mask=1,2,3` bound to the variant object is a proof of the variant
object's own statement; the adjudicator's expected statement/object bindings
point at the original task, so `ObjectMismatch`/`ConclusionMismatch` admission
classes are identity refusals, not proof failures.
