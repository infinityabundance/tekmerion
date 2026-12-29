# Montgomery development-corpus helper library (committed sources)

This directory holds the reproducible sources for the width-general Montgomery
multiplication development corpus helpers.  Nothing here depends on git-ignored
`.bench` scratch as a source input.

| path | role |
|---|---|
| `research/dev-corpus/shared/mont_telescopes.ml` | generic term constants, basic lemmas, parametric real weighted carry/borrow telescopes (`DEV_WC_TEL_N_R`, `DEV_WC_TEL_N_R_ALT`, `DEV_BOR_TEL_N_R_ALT`, ...), and carry/borrow zero lemmas (`MONT_CARRY_ZERO_LT`, `MONT_TOP_BORROW_ZERO`, ...).  Self-contained and compiles as `Mont_telescopes`; also bundled at the head of `Mont_help` for capture-interface compatibility. |
| `research/dev-corpus/mont/mont_help_extra.ml` | n = 4 helper lemmas, the T11.116.7 width-generic selection/correction lemmas (`mont_coprime_shift`, `mont_coprime_r_pow2`, `mont_t_lt_2p_gen`, `mont_select_mod_gen`, `mont_correction_gen`), their instantiation helpers, and the n = 4 instances (`MONT_SELECT_MOD`, `MONT_CORRECTION_N4`). |
| `research/dev-corpus/mont/mont_help_widths.ml` | generated per-width helpers `*_N5` .. `*_N9`; `MONT_SELECT_MOD_N5..N9` and `MONT_CORRECTION_N5..N9` are instantiated from the width-generic lemmas rather than re-proved per width. |
| `dev_corpus_mont_gen_mont_help_widths` (native; retired prototype `gen_mont_help_widths.py` in `research/rust-port-deletions.json`) | deterministic generator for `mont_help_widths.ml`; emits instantiations of the committed width-generic lemmas for widths 5–9 (no n = 4 proof-body copying). |
| `research/dev-corpus/mont/build_mont_help.sh` | compiles committed `dev_moduli.ml` and `mont_help.ml` (concatenation of the three sources above) via `tools/cap.sh`; optional `--load-test` compiles/links/runs `mont_help_load_test.ml`.  This is the kernel-replay library path and carries no preloaded-image marker. |
| `research/dev-corpus/mont/mont_help_load_test.ml` | focused load/typecheck test: links `Mont_help` (kernel-evaluating all proofs) and typechecks the named lemma bindings. |
| `research/dev-corpus/mont/dev_moduli.ml` | generated modulus constants plus the double-sum product lemmas (native `dev_corpus_mont` (`src/tools/dev_corpus_generators.rs`)). |
| `research/dev-corpus/mont/montmul_n4_base.tactic` | committed kernel-checked width-4 montmul answer template (`sha256 47158978…`, 54,416 B); **hand-guided** construction by the committed OCaml helpers, not emitted by the Rust emitter. |
| `src/tools/dev_corpus_generators.rs` (native layout helper; retired `gen_layout.py`) | deterministic instruction layout helper derived from committed native `dev_corpus_mont` (`src/tools/dev_corpus_generators.rs`) (no scratch imports). |
| `dev_corpus_mont_gen_tactics` (native; retired `gen_tactics.py`) | deterministic width-general montmul tactic constructor for widths 4..9; width 4 is the committed base template and widths 5..9 reproduce the **hand-guided** kernel-checked answers (`sha256 29f9cefe…` .. `801fb26c…`).  Variants: `--variant base` (default, kernel-checked answers), `--variant profile` (RSS/heap probes), `--variant opt` (phase-local proof-state pruning; kernel-checked at widths 4–6 in XCII.695), `--variant opt_profile`. |
| `tests/dev_corpus_mont_test_constructor.rs` (native; retired `test_constructor.py`) | deterministic constructor tests: base/template bytes, widths 4..9 answer sha256s, repeatability, variants, CLI and no-scratch/no-proof guard. |
| `dev_corpus_mont_gen_mont_help_image` (native; retired `gen_mont_help_image.py`) | deterministic emitter for the preloaded-image generator, loader module and semantic checker (reads committed helper sources + `tools/w1_hol_capture.ml` helpers only). |
| `research/dev-corpus/mont/build_mont_help_image.sh` | builds the preloaded helper library from committed sources (full real-kernel image build) or from the committed image with `--use-image`; verifies semantic equivalence, digest pin and load test; every OCaml step capped via `tools/cap.sh`. |
| `research/dev-corpus/mont/mont_help.image` | deterministic marshaled image of the 118 committed `Mont_help` theorem values (1,742,276 B, `sha256 2fed0993171e3f9ef74fea815eb4f99c8d0793098a79caec1083628aa0221bfe`); pure HOL ADT data, no closures. |
| `research/dev-corpus/mont/mont_help_image.semantics.txt` | canonical semantic table for all 118 theorems (conclusion/hypotheses SHA-256, axiom mask) compared against the loaded image table; `sha256 5fe7db983ddf325beb4d333775091f7b945edba7cc4dd9751887fdaa48e31a67`. |
| `research/dev-corpus/mont/mont_help_image.digest` | pinned image/semantics digests and committed input hashes (trusted-base pin; see decision 0005, fenced by decision 0009). |
| `research/dev-corpus/mont/sealed-manifest.json` | committed development-corpus manifest for the six ARM montmul widths 4..9 (synthetic; object/query paths under `research/dev-corpus/mont/`), required for the narrow dev opt-in. |
| `research/dev-corpus/mont/hand-guided-rows.json` | committed classification metadata marking the seven hand-guided dev rows (`arm.bignum_madd_dev_n4`, `arm.bignum_montmul_dev_n4..n9`) as **hand-guided** and **never emitted** by the Rust emitter, with source citations and the recorded emitter refusal signature. The dev-row census reads this file and reports `never_emitted`, not `drifted`; unmarked or input-drifted rows still fail closed. |
| `research/dev-corpus/mont/check_mont_help_image_replay.sh` | full-replay firing control (T11.114.3): rebuilds from committed proof sources with the real kernel (no `--use-image`), compares image and real semantic table byte-for-byte against the committed pins; `--compare-only` for unit tests. |
| `tests/t11_131_8f_batch/mont_help_preloaded_image.rs` (native) | deterministic unit tests for emitter repeatability, committed image/semantics pins, 118 bindings, axiom-mask/no-new-axiom, loader marker, default-deny guard, dev opt-in refusals and replay-control mismatch behavior. |
| `research/dev-corpus/mont/generic_inst_check.ml` / `run_generic_inst_check.sh` | kernel-checked instantiation equality and invalid-instantiation refusal harness for the width-generic selection/correction lemmas (T11.116.7; run under `tools/cap.sh`). |
| `tests/t11_131_8b_batch/generic_width_instantiation.rs` (native) | deterministic source/generator tests: generic statements contain no modulus/task/register specialisation, widths 4–9 are pure instantiations, generator determinism, refusal harness markers. |

The generated `.S`, `.o`, query and manifest corpus files are produced by
native `dev_corpus_mont` (`src/tools/dev_corpus_generators.rs`) and were not modified by the helper promotion.

**Hand-guided labels.** The widths 4..9 montmul answers and the width-4 madd
answer were constructed by the committed **hand-guided** OCaml helper sources
in this directory, not emitted by the Rust emitter. `hand-guided-rows.json`
records that classification; `dev_row_freeze_census` reports those rows as
`never_emitted` (with the exact refusal signature), not `drifted`. They remain
development-corpus only, not benchmark coverage or synthesis. Do not port the
hand-written OCaml strategies into the Rust emitter.

## Reproduce

```sh
target/debug/dev_corpus_mont_gen_mont_help_widths --check
target/debug/dev_corpus_mont_gen_tactics --out-dir /tmp/mont-answers
target/debug/dev_corpus_mont_gen_tactics --variant opt --width 5 --out /tmp/n5-opt.tactic
cargo test --offline --test dev_corpus_mont_test_constructor
target/debug/dev_corpus_mont --out .bench/xcii657/regen_mont   # dev_moduli.ml determinism
research/dev-corpus/mont/build_mont_help.sh .bench/xcii657/gen_lib --load-test

# Preloaded Mont_help image (T11.112.6): fast development library from the committed pin
research/dev-corpus/mont/build_mont_help_image.sh .bench/xcii706/preloaded \
  --use-image research/dev-corpus/mont/mont_help.image

# Full deterministic rebuild from committed proof sources (one real kernel load, ~45 s after T11.116.7; older baseline ~620 s)
research/dev-corpus/mont/build_mont_help_image.sh .bench/xcii706/build_run

# Trusted kernel-replay helper library (no preloaded marker; used for any
# admitted, sealed, reserve or official-evaluator capture)
research/dev-corpus/mont/build_mont_help.sh .bench/xcii657/gen_lib

# Periodic full-replay firing control for the image (real kernel, no --use-image)
research/dev-corpus/mont/check_mont_help_image_replay.sh \
  --workdir .bench/t111143/replay_check

# Generic instantiation/refusal test (kernel checked, ~45 s)
research/dev-corpus/mont/run_generic_inst_check.sh .bench/t111116_7/generic_inst

# Unit tests (no HOL run)
cargo test --offline --test t11_131_8f_python_test_batch mont_help_preloaded_image
cargo test --offline --test t11_131_8b_python_test_batch generic_width_instantiation
```

### Trust fence and exact capture commands (T11.114.3)

`tools/sealed_capture.sh` calls native `library_trust_guard` (`src/tools/library_trust_guard.rs`; retired prototype) before compile or
kernel execution.  A library with `TEKMERION_PRELOADED_IMAGE_MARKER`,
`TEKMERION_PRELOADED_IMAGE_MARKER_V1`, or `Marshal.from_string` is refused
(exit 3, `sealed: refused: preloaded-image ...`) unless the capture explicitly
passes `--allow-preloaded-image-dev-corpus` **and** the task, object, statement
and manifest are all under `research/dev-corpus/`, the task is listed in the
dev manifest, and the task is not a benchmark/reserve id.  Nothing about the
sealed-manifest, proof-reachability, expected/object digest or adjudicator
gates is weakened.

Development sweep with the fast image (development-corpus only):

```sh
research/dev-corpus/mont/build_mont_help_image.sh .bench/xcii706/preloaded \
  --use-image research/dev-corpus/mont/mont_help.image
tools/cap.sh --timeout 900 8G -- tools/sealed_capture.sh \
  --task arm.bignum_montmul_dev_n4.BIGNUM_MONTMUL_DEV_N4_CORRECT --arch arm \
  --statement research/dev-corpus/mont/query_montmul_n4.txt \
  --library-dir .bench/xcii706/preloaded/preloaded_lib \
  --extra-module dev_moduli --extra-module mont_help \
  --answer research/dev-corpus/mont/montmul_n4_base.tactic \
  --object research/dev-corpus/mont/bignum_montmul_dev_n4.o \
  --sealed-manifest research/dev-corpus/mont/sealed-manifest.json \
  --allow-preloaded-image-dev-corpus \
  --workdir .bench/xcii706/capture_dev_n4
```

Trusted kernel-replay path (no marker, accepted by the capture path without an
opt-in; this is the required path for any admitted/sealed/reserve/official-evaluator verdict):

```sh
research/dev-corpus/mont/build_mont_help.sh .bench/xcii657/gen_lib
tools/cap.sh --timeout 900 8G -- tools/sealed_capture.sh \
  --task arm.bignum_montmul_dev_n4.BIGNUM_MONTMUL_DEV_N4_CORRECT --arch arm \
  --statement research/dev-corpus/mont/query_montmul_n4.txt \
  --library-dir .bench/xcii657/gen_lib \
  --extra-module dev_moduli --extra-module mont_help \
  --answer research/dev-corpus/mont/montmul_n4_base.tactic \
  --object research/dev-corpus/mont/bignum_montmul_dev_n4.o \
  --sealed-manifest research/dev-corpus/mont/sealed-manifest.json \
  --workdir .bench/xcii657/capture_replay_n4
```

Equivalently use the `real_lib/` directory produced by a full
`build_mont_help_image.sh <OUT>` run; it is the same `build_mont_help.sh`
kernel-replay library and carries no marker.

## Preloaded helper image (T11.112.6)

Loading the committed `Mont_help` module normally evaluates all 118 top-level
`prove`s at native-executable startup (~620 s of each capture).  The preloaded
path keeps the original proof sources as the reproducible origin and replaces
only the theorem-value bindings with a deterministic marshaled image:

* the non-theorem definitions (`r_*`, `mont_*`, `mk_*` helpers) remain the
  verbatim committed prefix of `mont_telescopes.ml`;
* the image contains the `(name, thm)` pairs for all 118 committed theorem
  bindings (`Sequent` of pure term/type ADTs + axiom mask, no closures);
* the generated `mont_help.ml` embeds the expected image SHA-256, verifies the
  bytes before `Marshal.from_string`, checks the 118 unique names and that no
  theorem carries an axiom id outside `{1,2,3}`, then binds every original name;
* the sealed capture invocation is unchanged (`--extra-module dev_moduli
  --extra-module mont_help`); the capture manifest already hashes the generated
  `mont_help.ml`/`.cmx`/`.cmi`, so the embedded digest pins the image bytes;
* two independent full builds produced byte-identical images and semantic
  tables; the loaded-image semantic table matches the real-kernel table
  (conclusions, hypotheses, axiom masks) for all 118 theorems, and the width-4
  sealed capture verdict is identical (XCII.706).

Trust note: unmarshaling a theorem value bypasses kernel proof replay at
startup, so the pinned image digest is a trusted-base addition recorded in
`research/decisions/0005-preloaded-mont-help-image.md`, now fenced by
`research/decisions/0009-preloaded-image-trust-fence.md`.  The preloaded module
and library carry `TEKMERION_PRELOADED_IMAGE_MARKER_V1` and the marker file
`TEKMERION_PRELOADED_IMAGE_MARKER`; the sealed capture path default-denies them
for all normal captures, and the narrow development opt-in fails closed outside
`research/dev-corpus/`.  No `new_axiom` is introduced, no kernel code is changed,
and the image is development-corpus helper data only (no coverage or
generalisation claim).

The tactic constructor depends only on committed inputs: native `src/tools/dev_corpus_generators.rs` →
native `dev_corpus_mont` (`src/tools/dev_corpus_generators.rs`), and `montmul_n4_base.tactic`.  The width-5..9 helper
module (`mont_help_widths.ml`) is generated by native `dev_corpus_mont_gen_mont_help_widths` from
the committed width-generic lemmas in `mont_help_extra.ml` (T11.116.7).
Nothing reads `.bench/**` or human proofs at runtime.

`Mont_help` is a single module so existing mont captures keep the invocation
`--library-dir <dir> --extra-module dev_moduli --extra-module mont_help`.
The unoptimised kernel-replay path remains available via `build_mont_help.sh`
(and `build_mont_help_image.sh <OUT>`'s `real_lib/`); the preloaded
development path is `build_mont_help_image.sh` and requires
`--allow-preloaded-image-dev-corpus` on the sealed capture path.  The periodic
full-replay control is `check_mont_help_image_replay.sh`.

The stamped HOL Light kernel and approved prelude/defs are environment paths
(`HOL_LIGHT_DIR`, `APPROVED_LIB_DIR`), defaulting to the repository's capture
scratch locations; all helper sources are committed.
