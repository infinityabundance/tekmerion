# XCII.672 — fresh-seed x86 `bignum_madd` schedule-reordering validation (T11.108.11)

This experiment validates the XCII.670 generic schedule-order normalisation in
`src/tools/emit.rs` out-of-sample under a newly refrozen release engine
(base commit `58032b2`, branch `staging`, 8G cap). It has two parts:

* **Part B (re-check of previously passing XCII.669 variants).** The 16
  XCII.669 `checked` variants that XCII.670 did not rerun are derived from the
  committed XCII.669 and XCII.670 manifests (`checked` 26 minus the 31 rerun
  rows, of which 10 were previously passing). Each variant is emitted once with
  the refrozen release `emit_x86` and sealed-kernel-checked sequentially against
  its own object.
* **Part C (fresh-seed population).** A new schedule-reordering population is
  generated with fresh seed `6721` (window 3, 200-candidate budget, target 20
  distinct objects) from the committed XCII.464 generator machinery
  (read-only), deduplicated by object digest against the original object and
  481 selected digests from the prior madd manifests (XCII.464, XCII.533,
  XCII.534, XCII.548 and XCII.669 generator/variant manifests). Each selected
  variant is emitted once and sealed-kernel-checked sequentially.

All mutations are development-exposed same-algorithm schedule mutations. This is
not coverage, not blind synthesis and not independent construction; seed 6721
becomes development-exposed after this run. Verdicts bind to the variant object;
an answer digest equal to the standard answer is recorded but never treated as a
verification substitute.

## Files

- `generate_madd_variants.py` — adapted copy of the committed XCII.464/XCII.669
  generator machinery (read-only imports of
  `research/experiments/xcii464/asm_mutations.py` and `generate_variants.py`).
  It uses fresh seed 6721, cap 8G, ledger `.bench/xcii672/sessions.jsonl`,
  stages objects under `.bench/s2n-bignum/x86/generic/bignum_madd_xcii672_*.o`
  and writes `generator-manifest.json`.
- `run_sweep.py` — sequential sealed-kernel sweep over the 20 fresh variants
  (resumable via `.bench/xcii672/results.jsonl`; supports `--max N`); writes
  `variant-manifest.json` and `sweep-freeze.json`.
- `run_part_b.py` — derives, re-emits once and sequentially kernel-checks the
  16 Part B variants (resumable via `.bench/xcii672/part_b_results.jsonl`,
  emission cached per tag); writes `part_b-manifest.json`.
- `test_generator.py` — unit tests for layout/query derivation, seed freshness,
  prior-manifest dedupe loading and the capped emitter command.
- `generator-manifest.json` — fresh population, seed/provenance, source diffs,
  dedupe record, layout, object/query/answer digests and emitter statuses.
- `variant-manifest.json` — Part C per-variant kernel verdicts, object bindings,
  admission classes, residual/tactic text, elapsed times, counts and pass rates.
- `part_b-manifest.json` — Part B per-variant emission and kernel verdicts,
  object bindings, old XCII.669 answer digest comparison, admission classes,
  residual/tactic text, elapsed times and counts.
- `sweep-freeze.json` — frozen engine/artifact/library identity before/after the
  Part C sweep (frozen.json, `emit_x86`, `emit`, `Cargo.lock`, seeds, budgets).
- `research/receipts/xcii672-madd-fresh-seed.md` — task receipt.

## Inputs and frozen engine

- Source: `.bench/s2n-bignum/x86/generic/bignum_madd.S`
  (`731e447230bccb2bdcb5c914cd89917d7245a99858d7c09cb9950c657c345a4e`).
- Object: `.bench/s2n-bignum/x86/generic/bignum_madd.o`
  (`2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80`).
- Frozen query: `.bench/xcii339/x86madd/query.txt`
  (`2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18`).
- `research/sealed/frozen.json` sha256
  `ee004a74038838e1ec1607fcff094369f333964e4fdc35e4520f197f45997c15` pins
  `target/release/emit_x86` sha256
  `03b9d10944e2147f328b7b9617ad0a6fbdbcb9826d6992d25af2b16efc6f6446` (6,155,664 B),
  `target/release/emit` sha256
  `ccb9dbc85188b3d5038bd36dbff156190951243b9ced3261924e306df3ba02e3` (6,062,144 B)
  and `Cargo.lock` sha256
  `259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d` (2,392 B).
  Live files matched `frozen.json` before/after generation and before/after the
  sweeps.
- Baseline original madd answer: sha256
  `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`, 169,177 B.
  Original cmadd answer: sha256
  `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4`, 249,701 B.

## Fresh seed and dedupe (Part C)

Prior madd seeds: `[464, 4641, 4661, 5331, 5332, 5333, 5334, 5335, 5336, 6692]`
(XCII.464, 533, 534, 548, 669). Prior cmadd seeds: `[6551, 6552, 6553, 6641,
6642, 6643, 6661, 6662, 6663]`. Fresh seed: `6721`.

Dedupe manifests and object-digest counts:

| manifest | sha256 | selected object digests |
| --- | --- | ---: |
| `research/experiments/xcii464/manifest.json` | `c3c6986b17004210279575d9e91a358c0ac62bfc72ff482023c97c6b23ebc28c` | 150 |
| `research/experiments/xcii533/variant-manifest.json` | `c96b5ee969dd0d26fd06e65e4a08fcd9aa48a07387092f81a2fc27681b298a83` | 150 |
| `research/experiments/xcii534/generator-manifest.json` | `b151fc898ab44f48e71ce3b5228517ba5ca319610e754b36b6b408ce0762c595` | 50 |
| `research/experiments/xcii548/generator-manifest.json` | `ef60ddd95455636d89ae74dfa4598ceb262fe151f5aa1e60f216cef45f54be2d` | 148 |
| `research/experiments/xcii669/generator-manifest.json` | `93bff6386900b3d78e0d5a36f33ba09871e3becf6ab67b31457f2eee9c51ec42` | 20 |
| `research/experiments/xcii669/variant-manifest.json` | `51f71fe2dbe034d0c50aefe7755b807d0e63aa44930f29fd68eab8398ba94bb9` | 47 |
| union (plus original) | — | 481 prior + 1 original |

(`research/experiments/xcii464/variant-manifest.json` has the same 150-digest
set as `xcii464/manifest.json`; XCII.670's 31 rerun digests are a subset of the
XCII.669 variant-manifest set.)

Generation consumed 36 of 200 candidates: 16 duplicates (all
`prior-manifest`) were skipped, 20/20 distinct fresh variants were selected and
emitted; 0 assemble/source/layout/control-flow failures. All selected variants
preserve labels/branch targets/source control instructions and decoded control
flow.

## Results summary

| part | emitted | kernel checked | checked/emitted | admission classes |
| --- | ---: | ---: | ---: | --- |
| Part B re-check | 16/16 | 16/16 | 16/16 (100.0%) | {'ObjectMismatch': 16} |
| Part C fresh | 20/20 | 20/20 | 20/20 (100.0%) | {'ObjectMismatch': 20} |
| overall | 36/36 | 36/36 | 36/36 (100.0%) | {'ObjectMismatch': 36} |

All 16 Part B re-emissions have answer bytes identical to XCII.669. No capped,
compile/link, not-emitted, residual-goal or tactic-failure verdicts occurred.
The wrapper rc=5 on these variants is the expected adjudicator identity refusal
(`ObjectMismatch` for checked variants because the pinned expected object is the
original; the verdict binds to the variant object). Per-variant tables are in
`part_b-manifest.json`, `variant-manifest.json` and the task receipt.

## Re-running

```
python3 research/experiments/xcii672/test_generator.py
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii672/sessions.jsonl \
  python3 research/experiments/xcii672/generate_madd_variants.py
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii672/sessions.jsonl \
  python3 research/experiments/xcii672/run_part_b.py
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii672/sessions.jsonl \
  python3 research/experiments/xcii672/run_sweep.py
```

Every capped command uses `8G`; never two HOL/kernel sessions concurrently.

## Boundary

Part B re-checks previously development-exposed XCII.669 variants; Part C's
fresh seed becomes development-exposed after this run. A generated query changes
only the two layout numerals and is a specification-layout adaptation, not an
official benchmark pass@1 result. `checked` means a transcript verdict line with
`status=checked theorem=BIGNUM_MADD_CORRECT hyp=0 frees=0 axiom_mask=1,2,3` and
`object_sha256` equal to the variant's own object digest.
