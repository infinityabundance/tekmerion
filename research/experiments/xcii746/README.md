# XCII.746 — T11.114.5 almost-Montgomery square kernel/evaluator checks

Public-input kernel and official-evaluator checks for the four almost-Montgomery
square `_alt` rows emitted by the XCII.712 constructor generalisation:

| task | answer sha256 | bytes | sealed kernel replay | official evaluator |
|---|---|---|---|---|
| `arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT` | `297b8d16…` | 3,896 | `checked` (`hyp=0 frees=0 axiom_mask=1,2,3`) | `OK` (3.602 s) |
| `arm.bignum_montsqr_p384_alt.BIGNUM_AMONTSQR_P384_ALT_CORRECT` | `4271695c…` | 5,025 | compile refusal: `Unbound value mmlemma` | `OK` (16.098 s) |
| `x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT` | `aac1507c…` | 3,936 | `checked` (`hyp=0 frees=0 axiom_mask=1,2,3`) | `OK` (4.985 s) |
| `x86.bignum_montsqr_p384_alt.BIGNUM_AMONTSQR_P384_ALT_CORRECT` | `ef40690c…` | 5,846 | compile refusal: `Unbound value swlemma` | `OK` (21.046 s) |

All four answers were re-emitted with the current frozen release engine
(`emit` `1fd7e735…`, `emit_x86` `465e7133…`) and are byte-identical to the
XCII.712 answers. Public queries were copied verbatim from
`.bench/problems.json` into `queries/`; `harness-manifest.json` binds each
public query and public object digest (`sha256 de986245…`). No human proof file
was read, listed, or chmodded; the proof exposure log remains 0 lines.

The two p384 answers are not self-contained for the no-prefix sealed replay:
ARM p384_alt uses `mmlemma` without defining it, and x86 p384_alt defines
`mmlemma` but uses `swlemma` without defining it. The official benchmark harness
passes all four because its template supplies proof-local lemmas. Because two
kernel checks failed, no sanctioned admission or coverage change was made
(coverage remains 279/898). See `results.json` and
`research/receipts/xcii746-amontsqr-kernel-eval-checks.md`.

## Files

- `queries/` — public query text from `.bench/problems.json`.
- `harness-manifest.json` — public query/object digest bindings for the four
  sealed-capture invocations.
- `results.json` — machine-readable record derived from the kernel/evaluator
  logs and answer/object/query hashes.

## Commands (actual runs under `tools/cap.sh`, sequential)

```sh
tools/cap.sh --timeout 900 16G -- tools/sealed_capture.sh \
  --task <task> --arch <arm|x86> \
  --statement research/experiments/xcii746/queries/<task>.txt \
  --library-dir .bench/xcii34/gen --object <public .o> \
  --answer .bench/t11_114_5/answers/<task>.ans \
  --exec-ctor <ARM_MK_EXEC_RULE|X86_MK_CORE_EXEC_RULE> \
  --sealed-manifest research/experiments/xcii746/harness-manifest.json \
  --cap 16G --timeout 900 --workdir .bench/t11_114_5/sealed_<short>
```

Official evaluator (from `.bench/s2n-bignum-bench`, unmodified harness, one
task per fresh single-task workdir, `num_cores=1`):

```sh
python3 combine-answer-and-setup.py work-t11_114_5-<short> 1
bash run-answers.sh <eval-dir> 1
```

No admission, ledger, evidence-dimension or dashboard coverage claim is made.
