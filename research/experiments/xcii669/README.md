# XCII.669 — x86 `bignum_madd` schedule robustness under the frozen release engine

This experiment extends held-out schedule robustness evidence beyond `cmadd`
for x86 `bignum_madd` under the frozen release engine (base commit
`89da091`, branch `staging`). It has two parts:

* **Part A (transferred rows).** Re-emits the 27 XCII.464 schedule-reordering
  rows that XCII.542 found labelled `checked` only by answer-digest transfer,
  stages each object under
  `.bench/s2n-bignum/x86/generic/bignum_madd_xcii669_<idx>.o`, emits once with
  the frozen release `emit_x86`, and kernel-checks each answer against the
  variant's own object.
* **Part B (fresh-seed population).** Generates a genuinely new
  schedule-reordering population from fresh seed `6692` (window 3, 200-candidate
  budget, target 20 distinct objects), deduplicated against the original object
  and every selected object digest in the XCII.464 manifest, XCII.533 variant
  manifest, XCII.534 generator manifest and XCII.548 generator manifest
  (461 prior digests). Each selected variant is emitted once and kernel-checked.

All mutations are development-exposed madd schedule mutations. This is not
coverage, not blind synthesis, and not independent construction; the fresh seed
becomes development-exposed after this run.

## Files

- `generate_madd_variants.py` — adapted copy of the committed XCII.464
  generator machinery, importing `research/experiments/xcii464/asm_mutations.py`
  and `generate_variants.py` read-only. It preprocesses the original source,
  runs conservative independence-checked `generate_reorders` (window 3),
  assembles, checks labels/branch targets/source control instructions and
  decoded control flow, derives layout, generates the variant query (changing
  only the two layout numerals), verifies the baseline, and emits each selected
  variant once through `tools/cap.sh --timeout 300 12G` with an absolute
  `TEKMERION_CAP_LEDGER`.
- `run_sweep.py` — Part A preparation (`--prepare-part-a`: verify the XCII.542
  set, stage objects, emit once per row) and the sequential sealed-kernel sweep
  over both parts (resumable via `.bench/xcii669/results.jsonl`; supports
  `--max N` chunks). No two HOL/kernel sessions run concurrently.
- `test_generator.py` — unit tests for layout/query derivation, fresh seeds,
  prior-manifest dedupe loading and the capped emitter command.
- `generator-manifest.json` — fresh population, seed/provenance, source diffs,
  dedupe record, layout, object/query/answer digests and emitter statuses.
- `variant-manifest.json` — Part A and Part B per-variant kernel verdicts,
  object bindings, admission classes, exact exceptions, counts and pass rates.
- `research/receipts/xcii669-madd-schedule-verification.md` — task receipt.

## Inputs and frozen engine

- Source: `.bench/s2n-bignum/x86/generic/bignum_madd.S`
  (`731e447230bccb2bdcb5c914cd89917d7245a99858d7c09cb9950c657c345a4e`).
- Object: `.bench/s2n-bignum/x86/generic/bignum_madd.o`
  (`2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80`).
- Frozen query: `.bench/xcii339/x86madd/query.txt`
  (`2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18`).
- `research/sealed/frozen.json` sha256
  `b8a53011cc2759bdd416ab57725f11daa64d5b835adc2a8a0769f5f6df42e259` pins
  `target/release/emit_x86` sha256
  `546e88a43fed9ac5e6586478fc26be1cdad8e586a5130e0a0eba32eb482c93e2` (6147592 B),
  `target/release/emit` sha256
  `55b7d2205e7c14bb243b01fa577c4d4713f581db15706346ee1aaf1410029af9` (6054072 B),
  and `Cargo.lock` sha256
  `259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d` (2392 B).
  Live files were verified against `frozen.json` before and after generation
  and before and after the sweep; no rebuild/refreeze was performed.
- Baseline original madd answer: sha256
  `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`,
  169177 bytes.

## Fresh seed and dedupe

Prior madd seeds enumerated from committed manifests:
`[464, 4641, 4661, 5331, 5332, 5333, 5334, 5335, 5336]` (XCII.464 `464/4641/4661`, XCII.533
`5331/5332/5333`, XCII.534 `5334`, XCII.548 `5334/5335/5336`). The fresh
schedule-reordering seed is `6692` (not in those
sets or in the cmadd seed sets).

Dedupe manifests and selected-digest counts:

| manifest | sha256 | selected object digests |
| --- | --- | ---: |
| `research/experiments/xcii464/manifest.json` | `c3c6986b17004210279575d9e91a358c0ac62bfc72ff482023c97c6b23ebc28c` | 150 |
| `research/experiments/xcii533/variant-manifest.json` | `c96b5ee969dd0d26fd06e65e4a08fcd9aa48a07387092f81a2fc27681b298a83` | 150 |
| `research/experiments/xcii534/generator-manifest.json` | `b151fc898ab44f48e71ce3b5228517ba5ca319610e754b36b6b408ce0762c595` | 50 |
| `research/experiments/xcii548/generator-manifest.json` | `ef60ddd95455636d89ae74dfa4598ceb262fe151f5aa1e60f216cef45f54be2d` | 148 |
| union (plus original) | — | 461 prior + 1 original |

Generation selected 20 distinct fresh objects from
200 candidates
(consumed 37
attempts); 17
duplicates were skipped and 20/
20 variants were
emitted.

## Results summary

| part | emitted | kernel checked | checked/emitted | admission classes |
| --- | ---: | ---: | ---: | --- |
| transferred | 27/27 | 9/27 | 9/27 (33.33%) | {'ObjectMismatch': 9, 'TacticException': 18} |
| fresh | 20/20 | 17/20 | 17/20 (85.0%) | {'ObjectMismatch': 17, 'TacticException': 3} |
| overall / operator schedule_reordering | 47/47 | 26/47 | 26/47 (55.32%) | {'ObjectMismatch': 26, 'TacticException': 21} |

All 21 failures are `TacticException` (no residual-goals, no
capped, no compile/link failures, no not-emitted): `Failure("dest_eq")` on
14 variants and `Failure("hd")` on 7 variants. See
`research/receipts/xcii669-madd-schedule-verification.md` for the per-variant
verdict table and exact transcripts.

## Re-running

```
python3 research/experiments/xcii669/test_generator.py
python3 research/experiments/xcii669/generate_madd_variants.py
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii669/sessions.jsonl \
  python3 research/experiments/xcii669/run_sweep.py --prepare-part-a
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii669/sessions.jsonl \
  python3 research/experiments/xcii669/run_sweep.py --part all
```

## Boundary

Part A re-checks previously development-exposed XCII.464 schedule variants;
Part B's fresh seed becomes development-exposed after this run. A generated
query changes only the two layout numerals and is a specification-layout
adaptation, not an official benchmark pass@1 result. `checked` means a
transcript verdict line with `status=checked theorem=BIGNUM_MADD_CORRECT
hyp=0 frees=0 axiom_mask=1,2,3` and `object_sha256` equal to the variant's own
object digest. The wrapper rc=5 on these variants is the expected adjudicator
identity refusal (`ObjectMismatch` for checked variants because the pinned
expected object is the original; `TacticException` for failed variants). Answer
digest equality with the standard answer is recorded but is never used as a
verification substitute.
