# T2 multiplication slice — human proofs measured in HOL primitive inferences

- **Date:** 2026-12-01
- **Branch:** `staging`, base commit `6bdef3d`
- **Supersedes:** the "Inference count — unavailable" section of
  `research/receipts/t2-mul-human-baseline.md`. That section was true for the
  *unstamped* `.bench/hol-light` build. The project's stamped kernel
  `.bench/hol-light-stamp2` exposes `inference_count`, and the add/sub/neg
  baseline (`research/receipts/ix60-matched-inference.md`) was already measured
  with it. This receipt applies the **same instrument** to
  `BIGNUM_SQR_4_8_SUBROUTINE_CORRECT` and `BIGNUM_MUL_4_8_SUBROUTINE_CORRECT`.
- **Purpose:** make the multiplication-slice human cost comparable, in kind, to
  the add/sub/neg human costs. Wall-clock is unchanged; the new numbers are the
  primitive-inference deltas.

## 1. The instrument, and why this is the same one

`inference_count` is part of the stamped kernel
(`.bench/hol-light-stamp2/fusion.ml`):

```
95:      val inference_count : unit -> int
125:  let the_inference_count = ref 0
127:  let inference_count () = !the_inference_count
129:  let bump_inferences () = incr the_inference_count
```

`bump_inferences ()` is called once per primitive-rule invocation, so a delta is
the number of primitive inferences performed between two marks.

The marks are the ones `src/tools/dropin.rs::instrument_proof` (lines 1321–1372)
places in a human proof file, and the make target is the one
`src/tools/dropin.rs::build_logged` runs:

1. literal first line `let stamp_mark_<base> = inference_count ();;`
2. `let stamp_body_<base> = inference_count ();;` immediately after the shared
   `needs "arm/proofs/base.ml";;` line;
3. at end of file the `STAMP_*` harness, including
   `STAMP_INFERENCES = inference_count () - mark` (whole file) and
   `STAMP_INF_BODY = inference_count () - body` (proof body; the shared HOL
   Light bootstrap is excluded).

This is byte-for-byte the harness the IX.60 add/sub/neg table used, so the two
scopes are the same:

- **`STAMP_INFERENCES`** — whole-file delta from the first line (includes the
  inlined `base.ml` bootstrap).
- **`STAMP_INF_BODY`** — proof-body delta after `needs "arm/proofs/base.ml"`.
  This is the value IX.60 publishes as `human inf`, and it is the one to compare.

The only difference from `dropin measure` is the *planner*: `plan`/`SWEEP_OPS`/
`ARM_FAMILIES` enumerate add/sub/neg over modulus families and do not include
`fastmul`, so `dropin measure --only` cannot select these two tasks. The marks,
kernel and make recipe are unchanged; the driver below reproduces step 1–3 and
runs the same `make -j1 HOLDIR=.bench/hol-light-stamp2 fastmul/<base>.correct`
inside `.bench/dropin/arm` that `build_logged` runs.

Two facts make `.bench/dropin` a faithful stand-in for upstream:

```
$ diff -q .bench/dropin/arm/proofs/bignum_sqr_4_8.ml .bench/s2n-bignum/arm/proofs/bignum_sqr_4_8.ml
$ echo $?
0
$ diff -q .bench/dropin/arm/proofs/bignum_mul_4_8.ml .bench/s2n-bignum/arm/proofs/bignum_mul_4_8.ml
$ echo $?
0
```

## 2. Command actually run

`.bench/xcii3-sqr48/instrument_and_measure.sh` (scratch, git-ignored) inserts the
marks above, runs the capped `make`, restores the proof from a backup, and prints
the `STAMP_*` lines from the produced `.correct`:

```
bash .bench/xcii3-sqr48/instrument_and_measure.sh fastmul bignum_sqr_4_8 BIGNUM_SQR_4_8_SUBROUTINE_CORRECT
bash .bench/xcii3-sqr48/instrument_and_measure.sh fastmul bignum_mul_4_8 BIGNUM_MUL_4_8_SUBROUTINE_CORRECT
```

The `make` line inside the script is:

```
( cd .bench/dropin/arm && tools/cap.sh --timeout 1200 12G -- make -j1 HOLDIR=.bench/hol-light-stamp2 <dir>/<base>.correct )
```

`-B` is deliberately **not** used: `-B` also marks the `.o` out of date, and the
cross-assembler `aarch64-linux-gnu-as` is absent on this host (a `-B` dry run
produced `make: *** [Makefile:441: fastmul/bignum_sqr_4_8.o] Error 127`). The
`.native` and `.correct` are deleted instead, so the instrumented proof is newer
than the binary and is rebuilt and rerun. The restore is verified: after each run
`grep -c "stamp_mark_\|STAMP_INFERENCES" <proof>` prints `0`.

`free -g` immediately before each run:

```
               total        used        free      shared  buff/cache   available
Mem:             125          33          72           0          16          92
Swap:            125          48          76
```

(The rerun of `sqr` recorded `free=73, available=95`; same host, same cap.)

## 3. Result — `arm.bignum_sqr_4_8`

Proof: `.bench/human-baseline`-identical `arm/proofs/bignum_sqr_4_8.ml` (330
lines; Karatsuba 4×4 → 8, then the `sqr2` 2×2 recursion). Both
`BIGNUM_SQR_4_8_CORRECT` and the `_SUBROUTINE_CORRECT` wrapper are in the file,
so the delta covers both, exactly as the IX.60 human rows do.

Verbatim from `.bench/xcii3-sqr48/bignum_sqr_4_8/bignum_sqr_4_8.correct`
(`make` rc=0, no `Exception`/`error:` in the 22 199-line log):

```
STAMP_INF_BEFORE 14976842
STAMP_INF_AFTER 75942404
STAMP_INFERENCES 60965562
STAMP_INF_BODY_BEFORE 67582008
STAMP_INF_BODY 8360396
Running time: 27.000000 sec, Start unixtime: 1796164845.000000, End unixtime: 1796164872.000000
```

`cap.sh` line from `make.log`:

```
cap.sh: group=1103243 rc=0 sampled_group_peak_rss_kb=1680520 max_process_vmhwm_kb=1576276
```

**Determinism.** The same command was run a second time; the count lines were
identical (`STAMP_INFERENCES 60965562`, `STAMP_INF_BODY 8360396`). Only the
unix timestamps differ.

## 4. Result — `arm.bignum_mul_4_8`

Proof: `arm/proofs/bignum_mul_4_8.ml` (518 lines; Karatsuba 4×4 → 8).

Verbatim from `.bench/xcii3-sqr48/bignum_mul_4_8/bignum_mul_4_8.correct`
(`make` rc=0, no `Exception`/`error:` in the 22 305-line log):

```
STAMP_INF_BEFORE 14976842
STAMP_INF_AFTER 79132261
STAMP_INFERENCES 64155419
STAMP_INF_BODY_BEFORE 67582008
STAMP_INF_BODY 11550253
Running time: 27.000000 sec, Start unixtime: 1796164759.000000, End unixtime: 1796164786.000000
```

```
cap.sh: group=1100891 rc=0 sampled_group_peak_rss_kb=1763464 max_process_vmhwm_kb=1601732
```

## 5. Comparison to the add/sub/neg human baseline

`human inf` in `ix60-matched-inference.md` is the `STAMP_INF_BODY` delta under
the same kernel and marks. Arm rows there span 2 704 476 (`secp256k1/neg`) to
8 835 293 (`p521/add`). The multiplication slice is therefore in the same band,
and (as expected for a 4×4 Karatsuba recursion) above the small-family
add/sub/neg rows:

| task | `STAMP_INFERENCES` (whole file) | `STAMP_INF_BODY` (comparable `human inf`) | wall s |
|---|---:|---:|---:|
| `arm.bignum_sqr_4_8` | 60 965 562 | **8 360 396** | 27 |
| `arm.bignum_mul_4_8` | 64 155 419 | **11 550 253** | 27 |

Do **not** read the whole-file column as a proof size. `STAMP_INFERENCES` is
already a delta (`STAMP_INF_AFTER - STAMP_INF_BEFORE`), so the initial counter
value `14 976 842` is **not** included in it. The inlined HOL Light bootstrap is
the difference between the two deltas:

```
60 965 562 (whole-file) - 8 360 396 (proof body) = 52 605 166  bootstrap
67 582 008 (STAMP_INF_BODY_BEFORE) - 14 976 842 (STAMP_INF_BEFORE) = 52 605 166
```

Read `STAMP_INF_BODY` as the comparable proof size; the whole-file column is that
figure plus the shared bootstrap.

## 6. Scope and limits

- This measures the **human** (upstream, unmodified) proof files, not a generated
  proof. It does not by itself compare generated against human cost; it supplies
  the human denominator that was missing from `t2-mul-human-baseline.md`.
- In inference count `STAMP_INF_BODY` is the only comparable number; the
  wall-clock `Running time` (26 s / 28 s in `t2-mul-human-baseline.md`, 27 s here)
  is a separate metric and is not derived from the counter.
- The `.bench` tree, binaries and logs are working artefacts and are git-ignored.
  The receipt is the tracked evidence; the numbers above are copied from the
  `.correct` files it names.
- The `sqr2`-based inner 64-bit squarings are exactly why the
  multiplication-column engine cannot reuse its 64×64 lift here; see
  `research/receipts/xcii3-sqr48-obstruction.md` §5.
