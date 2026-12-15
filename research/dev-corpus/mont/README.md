# Montgomery development-corpus helper library (committed sources)

This directory holds the reproducible sources for the width-general Montgomery
multiplication development corpus helpers.  Nothing here depends on git-ignored
`.bench` scratch as a source input.

| path | role |
|---|---|
| `research/dev-corpus/shared/mont_telescopes.ml` | generic term constants, basic lemmas, parametric real weighted carry/borrow telescopes (`DEV_WC_TEL_N_R`, `DEV_WC_TEL_N_R_ALT`, `DEV_BOR_TEL_N_R_ALT`, ...), and carry/borrow zero lemmas (`MONT_CARRY_ZERO_LT`, `MONT_TOP_BORROW_ZERO`, ...).  Self-contained and compiles as `Mont_telescopes`; also bundled at the head of `Mont_help` for capture-interface compatibility. |
| `research/dev-corpus/mont/mont_help_extra.ml` | n = 4 helper lemmas, including the two n = 4 proof blocks (`MONT_SELECT_MOD`, `MONT_CORRECTION_N4`) used as templates for widths 5–9. |
| `research/dev-corpus/mont/mont_help_widths.ml` | generated per-width helpers `*_N5` .. `*_N9`. |
| `research/dev-corpus/mont/gen_mont_help_widths.py` | deterministic generator for `mont_help_widths.ml`; reads the n = 4 proof blocks from committed `mont_help_extra.ml`. |
| `research/dev-corpus/mont/build_mont_help.sh` | compiles committed `dev_moduli.ml` and `mont_help.ml` (concatenation of the three sources above) via `tools/cap.sh`; optional `--load-test` compiles/links/runs `mont_help_load_test.ml`. |
| `research/dev-corpus/mont/mont_help_load_test.ml` | focused load/typecheck test: links `Mont_help` (kernel-evaluating all proofs) and typechecks the named lemma bindings. |
| `research/dev-corpus/mont/dev_moduli.ml` | generated modulus constants plus the double-sum product lemmas (`tools/dev_corpus_mont.py`). |

The generated `.S`, `.o`, query and manifest corpus files are produced by
`tools/dev_corpus_mont.py` and were not modified by the helper promotion.

## Reproduce

```sh
python3 research/dev-corpus/mont/gen_mont_help_widths.py --check
python3 tools/dev_corpus_mont.py --out .bench/xcii657/regen_mont   # dev_moduli.ml determinism
research/dev-corpus/mont/build_mont_help.sh .bench/xcii657/gen_lib --load-test
```

`Mont_help` is a single module so existing mont captures keep the invocation
`--library-dir <dir> --extra-module dev_moduli --extra-module mont_help`.

The stamped HOL Light kernel and approved prelude/defs are environment paths
(`HOL_LIGHT_DIR`, `APPROVED_LIB_DIR`), defaulting to the repository's capture
scratch locations; all helper sources are committed.
