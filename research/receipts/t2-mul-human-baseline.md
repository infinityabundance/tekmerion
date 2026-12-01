# T2 multiplication-slice — measured human-proof baseline

- **Date:** 2026-12-01
- **Branch:** `staging`
- **Purpose:** receipt for the T2 *First slice* baseline in
  `research/telos-research-register.md` (§T2). All numbers below are verbatim
  command output; nothing is hand-typed.
- **Scope of the number:** the wall-clock `Running time` printed by the proof's own
  harness (`build-proof.sh` template shape: `Unix.time()` around `loadt <proof>`),
  for the *native* (`ocamlopt`) build, one proof at a time, capped. It excludes the
  TACLOGGER tracing pass of the upstream `tools/build-proof.sh`, because
  `TACLOGGER_DIR`/`tracer` is not present in this tree (see *Inference count* below).

## Environment

Host at run time (`free -g` before each run):

```
              total        used        free      shared  buff/cache   available
Mem:             125          30          86           0           8          94
```

- HOL switch: `.bench/hol-light-stamp2` (OCaml 5.4.0), `hol_lib.cmxa` native archive.
- s2n-bignum tree: `.bench/s2n-bignum`; object files `arm/fastmul/bignum_{sqr,mul}_4_8.o`
  pre-present (no cross-assembler needed; `aarch64-linux-gnu-as` is absent).
- Allocating steps run through `tools/cap.sh --timeout 3600 12G -- …`, `-j1`, sequential.

## Method (mirrors `tools/build-proof.sh` without the tracer)

Working dir `.bench/mul_measure` (git-ignored). For `NAME ∈ {sqr, mul}`:

```
# 1. inline the proof (base.ml + proof) into one OCaml source
cd .bench/s2n-bignum   # so `needs "arm/proofs/base.ml"` and define_assert_from_elf resolve
eval "$(opam env --switch /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp2 --set-switch)"
export HOLLIGHT_DIR=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp2
ocaml "$HOLLIGHT_DIR/inline_load.ml" .bench/mul_measure/template_$NAME.ml .bench/mul_measure/inlined_$NAME.ml

# 2. compile (capped) and link — same compiler flags as build-proof.sh
cd .bench/mul_measure
OCAMLRUNPARAM=l=2000000000 tools/cap.sh --timeout 3600 12G -- \
  ocamlopt.byte -pp "$($HOLLIGHT_DIR/hol.sh -pp)" -I "$HOLLIGHT_DIR" -I +unix -c \
  hol_lib.cmxa inlined_$NAME.ml -o inlined_$NAME.cmx -w -a
ocamlfind ocamlopt -package zarith,unix -linkpkg hol_lib.cmxa -I "$HOLLIGHT_DIR" \
  inlined_$NAME.cmx -o proof_$NAME.native

# 3. run from the s2n-bignum root (the object is read at runtime, relative to cwd)
cd .bench/s2n-bignum
tools/cap.sh --timeout 3600 12G -- .bench/mul_measure/proof_$NAME.native
```

Template body (`template_{sqr,mul}.ml`), verbatim:

```
let s2n_bignum_build_proof_start_time = Unix.time();;
loadt "arm/proofs/bignum_sqr_4_8.ml";;      # (bignum_mul_4_8.ml for mul)
check_axioms ();;
Printf.printf "MEASURE_BIGNUM_SQR_4_8_CORRECT hyps=%d\n%!" (List.length (hyp BIGNUM_SQR_4_8_CORRECT));;
let s2n_bignum_build_proof_end_time = Unix.time();;
Printf.printf "Running time: %f sec, Start unixtime: %f, End unixtime: %f\n" (s2n_bignum_build_proof_end_time -. s2n_bignum_build_proof_start_time) s2n_bignum_build_proof_start_time s2n_bignum_build_proof_end_time;;
```

## Result — `arm.bignum_sqr_4_8` (Karatsuba, `arm/proofs/bignum_sqr_4_8.ml`, 330 lines)

Verbatim tail of `run_sqr.log` (rc=0):

```
MEASURE_BIGNUM_SQR_4_8_CORRECT hyps=0
Running time: 26.000000 sec, Start unixtime: 1796153017.000000, End unixtime: 1796153043.000000
cap.sh: group=864399 rc=0 sampled_group_peak_rss_kb=212668 max_process_vmhwm_kb=212668
```

## Result — `arm.bignum_mul_4_8` (Karatsuba, `arm/proofs/bignum_mul_4_8.ml`, 518 lines)

Verbatim tail of `run_mul.log` (rc=0):

```
MEASURE_BIGNUM_MUL_4_8_CORRECT hyps=0
Running time: 28.000000 sec, Start unixtime: 1796153097.000000, End unixtime: 1796153125.000000
cap.sh: group=866952 rc=0 sampled_group_peak_rss_kb=221044 max_process_vmhwm_kb=221044
```

Native binaries: `proof_sqr.native` sha256 `eee64ab8…79bef`, `proof_mul.native`
sha256 `4c8099b5…27bd0`; compile steps peaked at ~1.6 GB RSS (capped, rc=0).

## Inference count — unavailable, stated exactly

The kernel's `thm` representation in this HOL build is
`Sequent of (term list * term) * int`, where the `int` is a *dependency mask*
(`stamp_of` / `footprint_of` in `fusion.ml`), not an inference counter. There is no
`proof_size`/`proof_node_count` in `Hol_lib` (`grep` over `hol_lib.cmi` finds none).
Per-inference counts in this project come from the TacticTrace `tracer`
(`tools/run_traces.sh` requires `$TT/tracer`), and `TACLOGGER_DIR` is unset and no
`tracer` exists under `.bench/s2n-bignum` or `.bench`. Therefore the honest report is:
**wall-clock measured (above); inference count not obtainable in this environment.**
The comparator for T2 is correspondingly stated on wall-clock `Running time` (and, once
the tracer is provisioned, inference count).

## Discrepancy vs the brief (tree is truth)

The brief states "No `UNOPT` objects are present in the tree." This holds for the
4_8 pair, but `.bench/s2n-bignum/arm/fastmul/unopt/` *does* contain
`bignum_mul_8_16_base.o` and `bignum_sqr_8_16_base.o` (the schoolbook 8x16
variants). These are the intended easy sub-targets (schoolbook column sum), but
they are the 8_16 size, not 4_8; there is no schoolbook 4_8 object.
